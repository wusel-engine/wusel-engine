// SPDX-License-Identifier: GPL-3.0-or-later

//! What Settlers IV tells its player, apart from the chat (option `message_list`): a box over the
//! lower edge beside the side panel. In it are the messages somebody can still do something about,
//! those that are done, and beside them (below a tab of its own where there is little room) what
//! people say. A message is done when its reason is gone, or when somebody puts it away. The same
//! message from several places is one line; every click goes to the next of them.

use super::edges::WIDTH as PANEL_WIDTH;
use super::script::{Msg, game_seconds, hms};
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
const HEAD: f32 = 22.0;
/// Less than this, and the chat has no place beside the messages.
const TWO: f32 = 760.0;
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
    pub what: What,
    pub tick: u32,
}

/// What it is about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum What {
    Notice(Notice),
    /// A site where nothing happens, and how far it was ([`far`]).
    Site(u32),
}

/// How far a site is: more with everything that is done there.
pub fn far(site: &wusel_game::entity::Site) -> u32 {
    let dug = site.level_total.saturating_sub(site.level_left);
    dug + site.work_done + u32::from(site.stage) + site.consumed.map(u32::from).iter().sum::<u32>()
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
    Open,
    Done,
    Chat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    Tab(Tab),
    Older(Tab),
    Newer(Tab),
    Close,
    /// The message with this number: there, or away with it.
    Go(usize),
    Away(usize),
    /// All of the open ones.
    AllAway,
    Write,
    /// Whom the line is for: the next ones.
    Hearers,
}

/// A line as it is drawn, and what it says in full if it had to be cut.
type Cut = (String, Option<String>);

#[derive(Default)]
pub struct News {
    pub(super) open: bool,
    tab: Tab,
    /// So many lines back: of the messages, and of the chat.
    back: [usize; 2],
    chat: Vec<Said>,
    /// The last line came then, while the box was closed.
    talk: Option<Instant>,
    typing: Option<String>,
    may_chat: bool,
    /// Whom the lines are for, if there is a choice.
    to: Option<String>,
    /// When the reasons were looked at last.
    looked: u32,
    drawn: Vec<([f32; 4], Press, Option<String>)>,
    area: Option<[f32; 4]>,
    /// Where the chat begins if it stands beside the messages.
    beside: Option<f32>,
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
        What::Notice(what) => what,
        What::Site(then) => {
            let site = |(id, uid): (u32, u32)| g.entities.get(id).filter(|e| e.alive && e.uid == uid && e.owner == me).and_then(|_| g.entities.building(id)?.site.as_ref());
            return spot.house.and_then(site).is_some_and(|s| far(s) == then);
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
        self.area.is_some_and(|a| inside(a, (x, y)))
    }

    /// What is under the pointer: a number for it, and what the label says.
    pub(super) fn tip(&self, x: f32, y: f32) -> Option<(u64, Option<String>)> {
        if !self.covers(x, y) {
            return None;
        }
        let at = self.drawn.iter().rposition(|d| inside(d.0, (x, y)));
        Some((at.map_or(0, |i| 1 + i as u64), at.and_then(|i| self.drawn[i].2.clone())))
    }

    fn talks(&self) -> bool {
        self.typing.is_some() || self.talk.is_some_and(|t| t.elapsed() < TALK)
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
        self.news.chat.len()
    }

    /// What people have said (there are `all` lines, `new` are those not known yet: who, which
    /// player that is, what) and who writes now. `chat`: that is possible, and whom it is for if
    /// there is a choice.
    pub fn hear(&mut self, all: usize, new: Vec<(String, Option<u8>, String)>, typing: Option<&str>, chat: Option<Option<String>>) {
        let tick = self.script.tick;
        let news = &mut self.news;
        news.chat.truncate(all);
        for (who, by, text) in new {
            news.chat.push(Said { tick, who, by, text });
            news.talk = Some(Instant::now());
        }
        if typing.is_some() && news.typing.is_none() {
            news.back[1] = 0;
        }
        news.typing = typing.map(str::to_string);
        news.may_chat = chat.is_some();
        news.to = chat.flatten();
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
            self.news.area = None;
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

    fn listed(&self, tab: Tab) -> Vec<usize> {
        let all = self.script.messages.iter().enumerate();
        all.filter(|(_, m)| !m.hidden && m.done == (tab == Tab::Done)).map(|(i, _)| i).collect()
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
        let step = |tab: Tab| usize::from(tab == Tab::Chat);
        match press {
            Some(Press::Tab(tab)) => {
                self.news.tab = tab;
                self.news.back[step(tab)] = 0;
            }
            Some(Press::Older(tab)) => self.news.back[step(tab)] += 1,
            Some(Press::Newer(tab)) => self.news.back[step(tab)] = self.news.back[step(tab)].saturating_sub(1),
            Some(Press::Close) => self.close_messages(),
            Some(Press::Go(n)) => return Some(self.follow_message(n)),
            Some(Press::Away(n)) => {
                if let Some(m) = self.script.messages.get_mut(n) {
                    // (from the list of what is done it goes for good)
                    (m.hidden, m.done) = (m.done, true);
                }
            }
            Some(Press::AllAway) => self.script.messages.iter_mut().for_each(|m| m.done = true),
            Some(Press::Write) => return Some(UiEvent::Write),
            Some(Press::Hearers) => return Some(UiEvent::Hearers),
            None => {}
        }
        Some(UiEvent::Clicked)
    }

    /// The wheel over the box: older or newer lines.
    pub(super) fn news_wheel(&mut self, (x, y): (f32, f32), up: bool, steps: u32) -> bool {
        if !self.news.covers(x, y) {
            return false;
        }
        let chat = !self.news.open || self.news.tab == Tab::Chat || self.news.beside.is_some_and(|from| x >= from);
        let back = &mut self.news.back[usize::from(chat)];
        *back = if up { *back + steps as usize } else { back.saturating_sub(steps as usize) };
        true
    }

    /// The box, if it is open or somebody has just said something.
    pub(super) fn draw_news(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef) {
        self.news.drawn.clear();
        (self.news.area, self.news.beside) = (None, None);
        if !self.has_chat() || !(self.news.open || self.news.talks()) {
            return;
        }
        let (width, height) = (self.screen.0 as f32, self.screen.1 as f32);
        let area_width = (width - PANEL_WIDTH).max(200.0).min(width);
        let left = width - area_width;
        let line = if self.touch { 28.0 } else { 18.0 };
        let rows = if height < 700.0 || self.touch { 3 } else { 5 };
        let has_chat = self.news.may_chat || self.news.typing.is_some() || !self.news.chat.is_empty();
        let two = has_chat && self.news.open && area_width >= TWO;
        let high = 2.0 * FRAME + HEAD + rows as f32 * line;
        let area = [left, height - high, area_width, high];
        if see_through() {
            batch.push_rect(white, area, [0, 0, 0, 128]);
        } else {
            self.draw_box(gpu, cache, sets, batch, area);
        }
        self.news.area = Some(area);
        let inner = [area[0] + FRAME, area[1] + FRAME, area[2] - 2.0 * FRAME, area[3] - 2.0 * FRAME];
        if self.news.open && (two || !has_chat) && self.news.tab == Tab::Chat {
            self.news.tab = Tab::Open;
        }
        if !self.news.open {
            // only what is said
            return self.draw_chat(gpu, cache, sets, batch, white, inner, line, true);
        }
        if two {
            let half = (inner[2] * 0.55).floor();
            self.news.beside = Some(inner[0] + half - FRAME / 2.0);
            self.draw_messages(gpu, cache, sets, batch, white, [inner[0], inner[1], half - FRAME, inner[3]], line, false);
            batch.push_rect(white, [inner[0] + half - FRAME / 2.0, inner[1], 1.0, inner[3]], super::glance::UNDER);
            self.draw_chat(gpu, cache, sets, batch, white, [inner[0] + half, inner[1], inner[2] - half, inner[3]], line, false);
        } else if self.news.tab == Tab::Chat {
            self.draw_chat(gpu, cache, sets, batch, white, inner, line, false);
            self.draw_tabs(gpu, cache, sets, batch, white, inner, true);
        } else {
            self.draw_messages(gpu, cache, sets, batch, white, inner, line, has_chat);
        }
        // (close, in the corner)
        let at = [inner[0] + inner[2] - 14.0, inner[1], 14.0, 14.0];
        self.draw_window_button(gpu, cache, sets, batch, 2, at);
        self.news.drawn.push(([at[0] - 4.0, at[1] - 6.0, at[2] + 10.0, at[3] + 12.0], Press::Close, Some(tr!("messages-close"))));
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

    /// The names of the lists. `chat`: the third one is there too.
    fn draw_tabs(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, [x, y, w, _]: [f32; 4], chat: bool) {
        let (device, queue) = gpu;
        let n = (self.listed(Tab::Open).len(), self.listed(Tab::Done).len());
        let mut names = vec![(Tab::Open, tr!("messages-open", n = n.0 as u32)), (Tab::Done, tr!("messages-done", n = n.1 as u32))];
        if chat {
            names.push((Tab::Chat, tr!("messages-chat")));
        }
        let mut left = x;
        for (tab, name) in names {
            let wide = self.text.line_width(&name, NAME).ceil() + 14.0;
            if left + wide > x + w - 20.0 {
                break;
            }
            let at = [left, y, wide, HEAD - 4.0];
            self.draw_button(gpu, cache, sets, batch, white, at, self.news.tab == tab, inside(at, self.pointer));
            self.text.draw(device, queue, &mut cache.atlas, batch, &name, NAME, at, Align::Center, true, false);
            self.news.drawn.push((at, Press::Tab(tab), None));
            left += wide + 4.0;
        }
        if self.news.tab == Tab::Open && n.0 > 1 {
            let name = tr!("messages-all-away");
            let wide = self.text.line_width(&name, LINE).ceil() + 14.0;
            let at = [x + w - 24.0 - wide, y, wide, HEAD - 4.0];
            if at[0] > left + 10.0 {
                self.draw_button(gpu, cache, sets, batch, white, at, false, inside(at, self.pointer));
                self.text.draw(device, queue, &mut cache.atlas, batch, &name, LINE, at, Align::Center, true, false);
                self.news.drawn.push((at, Press::AllAway, None));
            }
        }
    }

    /// Two arrows at the right end of the rows if there is more than fits; what is left for them.
    #[allow(clippy::too_many_arguments)]
    fn draw_arrows(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, [x, y, w, h]: [f32; 4], tab: Tab, more: bool) -> f32 {
        const SIDE: f32 = 25.0;
        for (n, top, press) in [(0, y, Press::Older(tab)), (1, y + h - SIDE, Press::Newer(tab))] {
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

    #[allow(clippy::too_many_arguments)]
    fn draw_messages(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, area: [f32; 4], line: f32, chat: bool) {
        let (device, queue) = gpu;
        self.draw_tabs(gpu, cache, sets, batch, white, area, chat);
        let tab = self.news.tab;
        let [x, y, w, h] = [area[0], area[1] + HEAD, area[2], area[3] - HEAD];
        let all = self.listed(tab);
        let room = (h / line) as usize;
        self.news.back[0] = self.news.back[0].min(all.len().saturating_sub(room));
        let w = self.draw_arrows(gpu, cache, sets, batch, [x, y, w, h], tab, all.len() > room);
        if all.is_empty() {
            let text = if tab == Tab::Done { tr!("messages-none-done") } else { tr!("messages-none") };
            self.text.draw(device, queue, &mut cache.atlas, batch, &text, LINE, [x + 4.0, y, w, line], Align::Left, true, false);
            return;
        }
        let time = self.text.line_width("0:00:00", TIME).ceil() + 8.0;
        let shown = &all[window(all.len(), self.news.back[0], room)];
        // (the newest last, as in the original's window)
        for (row, &n) in shown.iter().enumerate() {
            let Msg { text, icon, tick, spots, .. } = &self.script.messages[n];
            let (icon, tick, places) = (*icon, *tick, spots.len());
            let text = if places > 1 { format!("{text} (×{places})") } else { text.clone() };
            let at = [x, y + row as f32 * line, w, line];
            let away = [x + w - line, at[1], line, line];
            let over = inside(at, self.pointer) && !inside(away, self.pointer);
            self.text.draw(device, queue, &mut cache.atlas, batch, &hms(game_seconds(tick)), TIME, [x, at[1], time, line], Align::Left, true, false);
            self.draw_sign((device, queue), cache, sets, batch, icon, [x + time, at[1], 20.0, line]);
            let left = x + time + 24.0;
            let (short, full) = self.cut(&text, LINE, away[0] - left - 4.0);
            self.text.draw(device, queue, &mut cache.atlas, batch, &short, if over { LIT } else { LINE }, [left, at[1], w, line], Align::Left, true, false);
            self.news.drawn.push((at, Press::Go(n), full));
            // away with it
            let lit = inside(away, self.pointer);
            self.text.draw(device, queue, &mut cache.atlas, batch, "×", if lit { LIT } else { LINE }, away, Align::Center, true, false);
            self.news.drawn.push((away, Press::Away(n), Some(if tab == Tab::Done { tr!("messages-drop") } else { tr!("messages-away") })));
        }
    }

    /// A picture of the window with messages.
    fn draw_sign(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, icon: u16, [x, y, w, h]: [f32; 4]) {
        let sprite = sets.get(self.set).and_then(|gfx| cache.get(device, queue, gfx, icon.into(), 0));
        if let Some(s) = sprite {
            let k = (w / s.size[0]).min(h / s.size[1]).min(1.0);
            let (sw, sh) = (s.size[0] * k, s.size[1] * k);
            batch.push_rect(&s, [x + ((w - sw) / 2.0).round(), y + ((h - sh) / 2.0).round(), sw, sh], [255; 4]);
        }
    }

    /// What people say, and the line somebody writes. `alone`: without the box around the rest.
    #[allow(clippy::too_many_arguments)]
    fn draw_chat(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch, white: &SpriteRef, area: [f32; 4], line: f32, alone: bool) {
        let (device, queue) = gpu;
        if !alone && self.news.tab != Tab::Chat {
            self.text.draw(device, queue, &mut cache.atlas, batch, &tr!("messages-chat"), NAME, [area[0], area[1], area[2], HEAD - 4.0], Align::Left, true, false);
        }
        let head = if alone { 0.0 } else { HEAD };
        let [x, y, w, h] = [area[0], area[1] + head, area[2], area[3] - head];
        let write = self.news.may_chat || self.news.typing.is_some();
        let room = ((h / line) as usize).saturating_sub(write as usize).max(1);
        // every line from the last one up, until there are enough
        let time = self.text.line_width("0:00:00", TIME).ceil() + 8.0;
        let left = time + 24.0;
        let mut rows: Vec<(Option<usize>, String)> = Vec::new();
        let wanted = room + self.news.back[1] + 1;
        for n in (0..self.news.chat.len()).rev() {
            let Said { who, text, .. } = &self.news.chat[n];
            let whole = format!("{who}: {text}");
            let letters = &mut self.text;
            let wrapped = crate::painter::wrap(&whole, w - left - 33.0, |s| letters.line_width(s, LINE));
            rows.extend(wrapped.into_iter().enumerate().rev().map(|(i, l)| ((i == 0).then_some(n), l)));
            if rows.len() >= wanted {
                break;
            }
        }
        rows.reverse();
        self.news.back[1] = self.news.back[1].min(rows.len().saturating_sub(room));
        let place = [x, y, w, room as f32 * line];
        self.draw_arrows(gpu, cache, sets, batch, place, Tab::Chat, rows.len() > room);
        let shown = &rows[window(rows.len(), self.news.back[1], room)];
        let first = y + (room - shown.len()) as f32 * line;
        for (row, (n, text)) in shown.iter().enumerate() {
            let top = first + row as f32 * line;
            if let Some(Said { tick, by, .. }) = n.map(|n| &self.news.chat[n]) {
                let (time_text, by) = (hms(game_seconds(*tick)), *by);
                self.text.draw(device, queue, &mut cache.atlas, batch, &time_text, TIME, [x, top, time, line], Align::Left, true, false);
                // (its colour, as the original shows it)
                let icon = by.map_or(165, |by| 505 + self.worn.drawn(by.saturating_sub(1)) as u16);
                self.draw_sign((device, queue), cache, sets, batch, icon, [x + time, top, 20.0, line]);
            }
            self.text.draw(device, queue, &mut cache.atlas, batch, text, LINE, [x + left, top, w, line], Align::Left, true, false);
        }
        if write {
            let mut at = [x, y + room as f32 * line, w - 29.0, line];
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

    /// Beside the closed box's icon: how many wait.
    pub(super) fn draw_waiting(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch) {
        const ICON: usize = 59;
        let n = self.waiting();
        if n == 0 || !self.has_chat() || !self.is_open(ICON) {
            return;
        }
        let Some(at) = self.container(ICON).map(|c| [f32::from(c.x) + f32::from(c.width) + 3.0, f32::from(c.y), 40.0, f32::from(c.height)]) else { return };
        self.text.draw(device, queue, &mut cache.atlas, batch, &n.to_string(), NAME, at, Align::Left, true, false);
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
