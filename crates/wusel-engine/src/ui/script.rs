//! What map scripts show the player: the message log with the
//! incoming-message icon (container 59), the tutorial window, the clock
//! (container 74), the win/loss banner (container 72) and the mission
//! briefing page (container 35). The scene feeds `ScriptOutput`s in;
//! positions in the window follow the original's.

use super::news::{self, Spot};
use super::{Ui, UiEvent};
use crate::objects::{Sets, SpriteCache};
use crate::sprite::{Batch, SpriteRef};
use wusel_game::grid::Pos;
use wusel_game::screen::News;
use std::time::Instant;

/// The log goes by steps, so many a second however many pictures there are.
const STEPS: f64 = 30.0;
/// Time-out of a normal message in decrements (one every 20 steps, `DefaultMessageTimeOut / 2`).
const MSG_TTL: i32 = 60;
/// The letter beside the panel, and its images when it is lit (free and pressed).
pub(super) const LETTER: (usize, u16) = (59, 891);
pub(super) const LIT: [u16; 2] = [330, 331];
/// The arrow of the lessons, and how often a second it moves.
const ARROW: usize = 57;
const KNOCKS: f64 = 4.0;
/// How long it takes to light up or to go dark once, in seconds.
const SWELL: f64 = 0.7;
/// History limit (`MsgHistory` default), and with an archive (`news.rs`).
const MSG_HISTORY: usize = 100;
const ARCHIVE: usize = 2000;

pub struct Msg {
    pub text: String,
    pub pos: Option<Pos>,
    #[allow(dead_code)]
    pub at: Instant,
    /// Icon image (165 text, 168 errors, 505… a player's colour).
    pub icon: u16,
    /// Kind of a warning (`warnings::kind`), 0 = none.
    pub kind: u32,
    /// Remaining decrements, −1 = permanent.
    pub ttl: i32,
    /// It must be seen, whatever the settings say.
    pub forced: bool,
    /// Clicked away (still blocks duplicates until it expires).
    pub hidden: bool,
    /// Tick of the match when it came.
    pub tick: u32,
    /// Apart from the chat (`news.rs`): nothing to do about it any more, where it comes from, and
    /// how often somebody has gone there.
    pub done: bool,
    pub spots: Vec<Spot>,
    pub visits: usize,
}

#[derive(Default)]
pub struct ScriptUi {
    pub messages: Vec<Msg>,
    /// Newest message with a map position that was not looked at yet.
    pub unread: Option<Pos>,
    /// Tutorial window lines (main text, second line).
    pub tutorial: [String; 2],
    /// … and what the game calls these texts.
    pub tutorial_names: [String; 2],
    /// Clock: `Some(0)` elapsed time, `Some(s)` countdown to game second s.
    pub clock: Option<i32>,
    /// Not now, although the settings want one all the time.
    pub clock_off: bool,
    /// The goal of the match and how far everybody is.
    pub goal: Vec<String>,
    /// What a script asks.
    pub(super) asked: Option<super::asked::Shown>,
    /// The peace the players have agreed on.
    pub(super) peace: Option<wusel_match::agreed::Peace>,
    /// The minutes the match still runs ahead, and how much of the first of them is over.
    pub ahead: Option<(u32, f32)>,
    /// How fast the match runs, if not as usual.
    pub speed: Option<String>,
    /// Win/loss banner text.
    pub banner: Option<String>,
    /// Mission title and briefing text for the briefing page.
    pub briefing: Option<(String, String)>,
    /// The arrow of a lesson: a place in the panel, as it is in the files.
    pub marker: Option<[i32; 2]>,
    /// The cell a lesson speaks of.
    pub world_cursor: Option<Pos>,
    /// How wide a finger is on this screen, in pixels of the interface; 0 for a mouse.
    pub finger: f32,
    /// What was opened and pressed, for the lessons (`lesson.rs`).
    pub news: Vec<News>,
    /// Tutorial control mask: only these control ids react (None = all).
    pub allowed: Option<Vec<i32>>,
    /// Tutorial game: the window has a "next" button and sends events.
    pub tutorial_game: bool,
    /// Game tick (for the clock).
    pub tick: u32,
    /// Message window: index (into the visible messages) of the bottom
    /// row's message, and per row the visible message index shown there.
    pub bottom: usize,
    rows: [Option<usize>; 4],
    /// The windows as they are in the files, as those on the screen are made wider.
    pub(super) windows: std::collections::HashMap<usize, wusel_formats::guidat::Container>,
    /// The icon blinks (new messages).
    pub blink: bool,
    /// Since when it is lit, in seconds of the log.
    lit: f64,
    /// How old the log is, in seconds, and when that was counted.
    age: f64,
    counted: Option<Instant>,
    /// GUI sounds to play (bell 4 …), drained by the scene.
    pub sounds: Vec<u16>,
}

/// How wide the text of a lesson is, as in the original, by the width of the screen.
fn lesson_width(screen: u32) -> f32 {
    match screen {
        0..1024 => LESSON_LEAST,
        1024..1280 => 519.0,
        _ => 775.0,
    }
}

const LESSON_LEAST: f32 = 295.0;

/// On a phone the letters of the lessons are larger, so that one can read them: a line is as high as
/// a good quarter of a finger's width, if there is room beside the panel for as much text as the
/// original has at least.
fn letters_for(finger: f32, screen: u32) -> f32 {
    let line = crate::text::TextRenderer::line_height(11);
    let room = (screen as f32 - 209.0) / LESSON_LEAST;
    (0.28 * finger / line).min(1.6).min(room).max(1.0)
}

/// The messages are the original's in everything.
fn original_messages() -> bool {
    crate::options::value("message_list") == 0
}

/// Seconds of game time at tick `t` (`Game.Time`).
pub fn game_seconds(t: u32) -> i64 {
    (t as f32 * 0.071f32).trunc() as i64
}

pub fn hms(s: i64) -> String {
    format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

/// How bright the letter is so long after a message came, if it does not blink as in the original: it
/// lights up softly, goes dark once, lights up again and stays so. From 0 to 1.
fn glow(since: f64) -> f64 {
    let swells = (since / SWELL).clamp(0.0, 3.0);
    (1.0 - (swells * std::f64::consts::PI).cos()) / 2.0
}

impl ScriptUi {
    /// So much time is over. How many decrements of the time-outs that makes.
    fn goes_on(&mut self, seconds: f64) -> i32 {
        let decrements = |age: f64| (age * STEPS / 20.0) as i32;
        let before = decrements(self.age);
        // (after a pause of the whole program the messages are still there)
        self.age += seconds.min(0.5);
        decrements(self.age) - before
    }

    /// Something new for the letter. One that is lit goes dark and lights up again.
    fn light(&mut self) {
        self.lit = if self.blink { self.age - SWELL } else { self.age };
        self.blink = true;
    }
}

impl Ui {
    /// Text of a text name, or the name in angle brackets.
    pub fn text_named(&self, name: &str) -> String {
        self.texts
            .as_ref()
            .and_then(|t| t.by_name(name))
            .map(str::to_string)
            .unwrap_or_else(|| format!("<{name}>"))
    }

    /// Add a normal message (expires) to the message store.
    pub fn push_message(&mut self, text: String, pos: Option<Pos>, error: bool) {
        self.push_msg(text, pos, if error { 168 } else { 165 }, false, false);
    }

    /// A player shows a place: the key for the last message leads there.
    pub fn push_signal(&mut self, text: String, at: Pos, from: u8) {
        self.script.messages.retain(|m| m.text != text);
        let icon = 505 + self.worn.drawn(from.saturating_sub(1)) as u16;
        self.push_msg(text, Some(at), icon, false, false);
    }

    /// How something is now: said anew, also if it was so before.
    pub fn push_state(&mut self, text: String) {
        self.script.messages.retain(|m| m.text != text);
        self.push_message(text, None, false);
    }

    /// It is no longer so. The window that opened for it alone closes.
    pub fn take_state(&mut self, text: &str) {
        let before = self.script.messages.len();
        self.script.messages.retain(|m| m.text != text);
        if self.script.messages.len() == before {
            return;
        }
        self.messages_changed(false, false);
        // (the bar is as large as the player has made it)
        if !self.has_chat() && self.script.messages.iter().all(|m| m.hidden || m.done) {
            self.close_messages();
        }
    }

    /// A message of the game by the name of its text, unless the settings keep this kind away or
    /// the installed game has no such text.
    pub fn push_warning(&mut self, name: &str, kind: u32, spot: Spot) {
        if !crate::warnings::Wishes::now().lets(kind) {
            return;
        }
        let known = |name: &str| {
            let text = self.texts.as_ref()?.by_name(name)?.trim();
            (!text.is_empty() && text != "???").then(|| text.to_string())
        };
        // (the Trojans' machine has no text in some languages)
        let text = known(name).or_else(|| known("GUI_MSG_CATAPULT").filter(|_| name == "AO_GUI_MSG_BALIST"));
        if let Some(text) = text {
            self.push_kind(text, kind, spot);
        }
    }

    /// Words of our own, of one of the kinds of warnings.
    pub fn push_kind(&mut self, text: String, kind: u32, spot: Spot) {
        let at = spot.at;
        // (from several places: one line)
        let same = |m: &Msg| !m.done && !m.hidden && !m.spots.is_empty() && m.text == text;
        if self.has_chat()
            && let Some(n) = self.script.messages.iter().position(same)
        {
            let mut m = self.script.messages.remove(n);
            let known = m.spots.iter().any(|s| s.at == at);
            m.spots.retain(|s| s.at != at);
            m.spots.push(spot);
            (m.tick, m.pos) = (spot.tick, Some(at));
            self.script.messages.push(m);
            self.script.unread = Some(at);
            return self.messages_changed(!known, false);
        }
        self.push_msg(text, Some(at), crate::warnings::icon(kind), false, false);
        let apart = self.has_chat();
        if let Some(m) = self.script.messages.last_mut().filter(|m| m.pos == Some(at)) {
            m.kind = kind;
            if apart {
                (m.spots, m.ttl) = (vec![spot], -1);
            }
        }
    }

    /// The settings changed: warnings they no longer let through go.
    pub(super) fn filter_messages(&mut self) {
        let wishes = crate::warnings::Wishes::now();
        let before = self.script.messages.len();
        self.script.messages.retain(|m| wishes.lets(m.kind));
        if self.script.messages.len() != before {
            self.messages_changed(false, false);
        }
    }

    /// A permanent message (script texts, chat): never expires.
    pub fn push_permanent(&mut self, text: String, pos: Option<Pos>) {
        self.push_msg(text, pos, 165, true, false);
    }

    /// A script's own words that go again after so many seconds (0 and less: never).
    pub fn push_told(&mut self, text: String, pos: Option<Pos>, seconds: i32) {
        self.push_msg(text.clone(), pos, 165, seconds <= 0, false);
        if let Some(m) = self.script.messages.last_mut().filter(|m| seconds > 0 && m.text == text) {
            // (one step every 20 frames)
            m.ttl = seconds.saturating_mul(3).min(u16::MAX.into());
        }
    }

    /// A script's own words (`dbg.stm`): permanent, with the player's colour
    /// as its picture like a line of chat.
    pub fn push_literal(&mut self, text: String) {
        let icon = 505 + self.worn.drawn(self.player.saturating_sub(1)) as u16;
        self.push_msg(text, None, icon, true, false);
    }

    /// A forced message (save, win/lose): not dropped as a duplicate and
    /// pops the message window open (the folded bar has a line for it).
    pub fn push_forced(&mut self, text: String) {
        self.push_msg(text, None, 165, false, true);
    }

    fn push_msg(&mut self, text: String, pos: Option<Pos>, icon: u16, permanent: bool, forced: bool) {
        if text.trim().is_empty() {
            return;
        }
        // duplicates (same text and position as any stored entry) are dropped
        if !forced && self.script.messages.iter().any(|m| !m.done && m.text == text && m.pos == pos) {
            return;
        }
        if pos.is_some() {
            self.script.unread = pos;
        }
        let most = if self.has_chat() { ARCHIVE } else { MSG_HISTORY };
        if self.script.messages.len() >= most {
            let done = self.script.messages.iter().position(|m| m.done);
            self.script.messages.remove(done.unwrap_or(0));
        }
        let tick = self.script.tick;
        self.script.messages.push(Msg {
            text,
            pos,
            at: Instant::now(),
            icon,
            kind: 0,
            ttl: if permanent { -1 } else { MSG_TTL },
            forced,
            hidden: false,
            tick,
            done: false,
            spots: Vec::new(),
            visits: 0,
        });
        self.messages_changed(true, forced);
    }

    /// The store changed: refill the window (scrolled to the newest), blink
    /// the icon, ring the bell for new messages, pop the window for urgent
    /// ones.
    fn messages_changed(&mut self, new: bool, urgent: bool) {
        let n = self.script.messages.iter().filter(|m| !m.hidden && !m.done).count();
        self.script.bottom = n.saturating_sub(1);
        if self.script.tutorial_game {
            return;
        }
        let bar = self.has_chat();
        let open = if bar { !self.news.is_folded() } else { self.message_window().is_some() };
        // "Show messages" (PopupAllMsgs): every update pops the window open (the folded bar has a
        // line for it: `news`)
        let urgent = urgent || (new && crate::settings::get().show_messages && !bar);
        if urgent && !open {
            if bar {
                self.script.blink = true;
            } else {
                self.open_messages();
            }
            return;
        }
        if original_messages() {
            self.script.blink |= n > 0 && !open;
        } else if new && n > 0 && !open {
            self.script.light();
        } else if n == 0 {
            // (nothing is left to read)
            self.script.blink = false;
        }
        if new {
            self.script.sounds.push(4);
        }
    }

    /// The open message window container, if any.
    pub(super) fn message_window(&self) -> Option<usize> {
        self.open.iter().map(|d| d.container).find(|c| (60..=71).contains(c))
    }

    /// Where the open message window begins.
    pub fn messages_top(&self) -> Option<f32> {
        self.news.top().or_else(|| self.container(self.message_window()?).map(|c| f32::from(c.y)))
    }

    /// The same if it reaches as far to the right as this.
    pub(super) fn messages_top_at(&self, x: f32) -> Option<f32> {
        let window = self.message_window().and_then(|c| self.container(c)).map(|c| f32::from(c.x) + f32::from(c.width));
        window.or(self.news.end()).filter(|end| *end > x).and_then(|_| self.messages_top())
    }

    /// Message window container for the screen width and the extended
    /// tooltip option.
    fn message_container(&self) -> usize {
        let w = self.screen.0;
        let base = if w < 1024 {
            60
        } else if w < 1280 {
            62
        } else {
            64
        };
        base + usize::from(!super::has_long_help())
    }

    /// Put a bottom-anchored container (icon, window) at the screen bottom.
    fn place_bottom(&mut self, c: usize, x: i32) {
        let h = self.screen.1 as i32;
        if let Some(Some(cont)) = self.dat.containers.get_mut(c) {
            cont.x = x as _;
            cont.y = (h - cont.height as i32).max(0) as _;
        }
    }

    /// Show the message window (replaces the icon).
    pub(super) fn open_messages(&mut self) {
        let c = self.message_container();
        let x = self.container(c).map_or(206, |k| k.x as i32);
        self.place_bottom(c, x);
        self.open_container(c);
        self.script.blink = false;
        let n = self.script.messages.iter().filter(|m| !m.hidden).count();
        self.script.bottom = n.saturating_sub(1);
    }

    /// Close the message window and show the (steady) icon again.
    pub(super) fn close_messages(&mut self) {
        if let Some(c) = self.message_window() {
            self.open.retain(|d| d.container != c);
        }
        self.script.blink = false;
        self.show_message_icon();
    }

    fn show_message_icon(&mut self) {
        if self.script.tutorial_game || self.message_window().is_some() || self.has_chat() {
            return;
        }
        self.place_bottom(59, 209);
        self.open_container(59);
    }

    /// Per frame: time-outs (one decrement every 20 steps), the icon and
    /// its blinking (images 328/329 ↔ 330/331 every 5 steps).
    pub(super) fn messages_frame(&mut self) {
        let last = self.script.counted.replace(Instant::now());
        let gone = self.script.goes_on(last.map_or(0.0, |t| t.elapsed().as_secs_f64()));
        if gone > 0 {
            let (before, apart) = (self.script.messages.len(), self.has_chat());
            for m in self.script.messages.iter_mut() {
                if m.ttl > 0 {
                    m.ttl = (m.ttl - gone).max(0);
                }
                if apart && m.ttl == 0 {
                    (m.ttl, m.done) = (-1, true);
                }
            }
            self.script.messages.retain(|m| m.ttl != 0);
            if self.script.messages.len() != before {
                self.messages_changed(false, false);
            }
        }
        self.show_message_icon();
        self.fit_messages();
        let on = self.script.blink && original_messages() && (self.script.age * STEPS / 5.0) as u32 % 2 == 1;
        if let Some(k) = self.ctl(59, 891) {
            k.image = on.then_some((LIT[0], LIT[1]));
        }
    }

    /// How much of the lit letter lies over the dark one (0 to 255).
    pub(super) fn letter_glow(&self) -> u8 {
        if self.script.blink && !original_messages() { (glow(self.script.age - self.script.lit) * 255.0) as u8 } else { 0 }
    }

    /// Clicks in the icon and the message window.
    pub(super) fn messages_action(&mut self, c: usize, k: &super::Control) -> Option<UiEvent> {
        let visible = self.script.messages.iter().filter(|m| !m.hidden).count();
        match (c, k.id) {
            (59, 891) => self.open_messages(),
            (_, 968) => self.close_messages(),
            (_, 966) => self.script.bottom = self.script.bottom.saturating_sub(1),
            (_, 967) => {
                self.script.bottom = (self.script.bottom + 1).min(visible.saturating_sub(1))
            }
            (_, 958..=961) => {
                let row = (k.id - 958) as usize;
                let vi = self.script.rows.get(row).copied().flatten()?;
                let mut shown = (0..self.script.messages.len()).filter(|&i| !self.script.messages[i].hidden);
                let idx = shown.nth(vi)?;
                return Some(self.follow_message(idx));
            }
            _ => {}
        }
        Some(UiEvent::Clicked)
    }

    /// A click on a message: it goes, and the view goes where it tells of.
    pub(super) fn follow_message(&mut self, idx: usize) -> UiEvent {
        let apart = self.has_chat();
        let m = &mut self.script.messages[idx];
        if apart {
            // (one place after the other)
            let spot = m.spots.get(m.visits % m.spots.len().max(1)).copied();
            m.visits += 1;
            m.done |= m.spots.is_empty() && m.pos.is_none();
            let pos = spot.map(|s| s.at).or(m.pos);
            self.script.unread = None;
            return pos.map_or(UiEvent::Clicked, |at| UiEvent::Visit(at, spot.and_then(|s| s.house).map(|h| h.0)));
        }
        let pos = m.pos;
        if m.ttl >= 0 {
            m.hidden = true;
        }
        if pos == self.script.unread {
            self.script.unread = None;
        }
        let n = self.script.messages.iter().filter(|m| !m.hidden).count();
        self.script.bottom = self.script.bottom.min(n.saturating_sub(1));
        pos.map_or(UiEvent::Clicked, UiEvent::GoTo)
    }

    /// The same for the message that came last.
    pub fn newest_message(&mut self) -> Option<UiEvent> {
        let idx = self.script.messages.iter().rposition(|m| !m.hidden && !m.done)?;
        Some(self.follow_message(idx))
    }

    /// Whether a control may be used under the tutorial's control mask.
    pub(super) fn control_allowed(&self, container: usize, kind: u8, id: u16) -> bool {
        // the mask is honoured only with the tutorial helper; some
        // containers, types and ids are never masked
        const IDS: [u16; 12] = [610, 611, 612, 1021, 1022, 1023, 930, 1070, 1071, 1072, 1711, 1712];
        !self.script.tutorial_game
            || matches!(container, 36 | 37 | 57)
            || matches!(kind, 4 | 6 | 9 | 14 | 15)
            || IDS.contains(&id)
            || self
                .script
                .allowed
                .as_ref()
                .is_none_or(|v| v.contains(&(id as i32)))
    }

    /// `Tutorial.PressButton(dialog, control)`: act as if clicked.
    pub fn press_control(&mut self, dialog: i32, control: i32) -> Option<UiEvent> {
        let c = usize::try_from(dialog).ok()?;
        let k = self
            .container(c)?
            .controls
            .iter()
            .find(|k| k.id as i32 == control)?
            .clone();
        if !self.is_open(c) {
            self.open_container(c);
        }
        self.action(c, &k)
    }

    // ---- layout ----

    /// Banner rectangle (container 72): centred right of the panel, y 10.
    fn banner_rect(&self) -> [f32; 4] {
        let (w, h) = self
            .container(72)
            .map_or((256.0, 50.0), |c| (c.width as f32, c.height as f32));
        let x = 210.0 + ((self.screen.0 as f32 - 210.0 - w) / 2.0).max(0.0);
        [x, 10.0, w, h]
    }

    /// Clock rectangle (container 74): in the top right corner, whatever its file says.
    fn clock_rect(&self) -> [f32; 4] {
        let (w, h) = self
            .container(74)
            .map_or((70.0, 20.0), |c| (c.width as f32, c.height as f32));
        // (below the bar and the numbers)
        [self.corner_right() - w, self.glance.height() + self.pulse_height(), w, h]
    }

    /// Where the upper right corner ends: beside the buttons for fingers.
    pub(super) fn corner_right(&self) -> f32 {
        self.finger_row().map_or(self.screen.0 as f32, |r| r[0])
    }

    /// Tutorial window and its "next" line. The tutorial window
    /// (containers 66/68/70): right of the side bar at the bottom, 98 px
    /// high, its width by output width.
    pub(super) fn tutorial_rect(&self) -> [f32; 4] {
        let k = self.lesson_letters();
        let w = lesson_width(self.screen.0) * k;
        let high = (98.0 * k).round();
        [209.0, self.screen.1 as f32 - high, w.min((self.screen.0 as f32 - 209.0).max(LESSON_LEAST)), high]
    }

    /// So many times as large as in the original the letters of a lesson are.
    pub(crate) fn lesson_letters(&self) -> f32 {
        letters_for(self.script.finger, self.screen.0)
    }

    /// As much of the land as one sees during a lesson, beside `p`: without its text, and without
    /// the buttons for fingers. All of it, if `p` is to be seen.
    pub(crate) fn lesson_view(&self, land: [f32; 4], p: [f32; 2]) -> [f32; 4] {
        let [x0, y0, x1, y1] = land;
        let text = self.tutorial_shown().then(|| self.tutorial_rect());
        let under = text.is_some_and(|r| p[0] < r[0] + r[2] && p[1] >= r[1]);
        if !under && (x0..x1).contains(&p[0]) && (y0..y1).contains(&p[1]) {
            return land;
        }
        let right = self.help_at.filter(|_| self.touch).map_or(x1, |b| b[0] as f32);
        let top = self.finger_row().map_or(y0, |r| r[1] + r[3]).max(self.glance.height());
        [x0, top, right, text.map_or(y1, |r| r[1])]
    }

    /// As much of a line as there is room for.
    pub(super) fn shortened(&mut self, line: &str, font: u8, room: f32) -> String {
        let mut text = line.to_owned();
        let mut cut = text.clone();
        while self.text.line_width(&text, font) > room && cut.pop().is_some() {
            text = format!("{}…", cut.trim_end());
        }
        text
    }

    fn tutorial_shown(&self) -> bool {
        self.script.tutorial.iter().any(|t| !t.is_empty())
    }

    /// Overlay under a pixel (consumes the click).
    pub(super) fn overlay_hit(&self, x: f32, y: f32) -> bool {
        let inside = |r: [f32; 4]| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3];
        (self.tutorial_shown() && inside(self.tutorial_rect()))
            || (self.script.banner.is_some() && inside(self.banner_rect()))
            || self.question_hit(x, y)
    }

    pub(super) fn overlay_click(&mut self, x: f32, y: f32) -> Option<UiEvent> {
        let inside = |r: [f32; 4]| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3];
        if self.script.banner.is_some() && inside(self.banner_rect()) {
            return Some(UiEvent::EndGame);
        }
        if self.tutorial_shown() && inside(self.tutorial_rect()) {
            // the main text (top 68 px) resets, the second line ("click on
            // this text or press the space bar") advances
            if self.script.tutorial_game {
                let r = self.tutorial_rect();
                let below = y >= r[1] + 68.0 * self.lesson_letters();
                return Some(if self.script.goes_on(below) { UiEvent::TutorialNext } else { UiEvent::TutorialReset });
            }
            return Some(UiEvent::Clicked);
        }
        self.question_click(x, y)
    }

    /// Message window rows 958–961 (bottom row = newest shown): each
    /// message word-wrapped at the row width over consecutive rows, its
    /// icon on its first row; font 9, 10 while the mouse is over it.
    pub(super) fn fill_message_rows(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache: &mut SpriteCache,
    ) {
        let Some(c) = self.message_window() else {
            return;
        };
        let Some(cont) = self.container(c).cloned() else {
            return;
        };
        let width = cont
            .controls
            .iter()
            .find(|k| k.id == 958)
            .map_or(240.0, |k| k.width as f32 - 4.0);
        let with_time = news::with_time();
        let visible: Vec<(String, u16)> = self
            .script
            .messages
            .iter()
            .filter(|m| !m.hidden)
            .map(|m| {
                let time = if with_time { format!("{}  ", hms(game_seconds(m.tick))) } else { String::new() };
                (time + &m.text, m.icon)
            })
            .collect();
        let hovered = match self.hover {
            Some((hc, id)) if hc == c && (958..=961).contains(&id) => {
                self.script.rows[(id - 958) as usize]
            }
            _ => None,
        };
        let mut rows: [Option<(usize, String, Option<u16>)>; 4] = Default::default();
        let mut r = 4usize;
        let mut vi = self.script.bottom.min(visible.len().saturating_sub(1));
        while r > 0 && vi < visible.len() {
            let (text, icon) = &visible[vi];
            let lines = self.wrap_lines(device, queue, cache, text, 9, width);
            let n = lines.len().clamp(1, 4);
            let first = r as i32 - n as i32;
            for (li, line) in lines.iter().take(n).enumerate() {
                let row = first + li as i32;
                if row >= 0 {
                    rows[row as usize] = Some((vi, line.clone(), (li == 0).then_some(*icon)));
                }
            }
            if first <= 0 || vi == 0 {
                break;
            }
            r = first as usize;
            vi -= 1;
        }
        for (i, row) in rows.iter().enumerate() {
            let id = 958 + i as u16;
            let icon_id = 962 + i as u16;
            self.script.rows[i] = row.as_ref().map(|r| r.0);
            match row {
                Some((vi, text, icon)) => {
                    self.set_text(c, id, text.clone());
                    if let Some(k) = self.ctl(c, id) {
                        k.font = (hovered == Some(*vi)).then_some(10);
                    }
                    self.set_hidden(c, icon_id, icon.is_none());
                    if let (Some(img), Some(k)) = (icon, self.ctl(c, icon_id)) {
                        k.image = Some((*img, 0));
                    }
                }
                None => {
                    self.set_text(c, id, String::new());
                    self.set_hidden(c, icon_id, true);
                }
            }
        }
        // the chat entry is not used here
        self.set_hidden(c, 969, true);
    }

    // ---- briefing page ----

    pub(super) fn fill_briefing(&mut self) {
        let Some(c) = self.container(35).cloned() else {
            return;
        };
        // as in the original: the title is the text "Briefing", the body
        // the mission's briefing text
        let (_, body) = self.script.briefing.clone().unwrap_or_default();
        let title = self.text_id(880);
        for k in &c.controls {
            match k.kind {
                4 => {
                    self.set_text(35, k.id, title.clone());
                    // (in some languages the original's letters go beyond the page)
                    let room = f32::from(c.width) - 30.0;
                    let smaller = [k.font, 3, 7].into_iter().find(|f| self.text.line_width(&title, *f) <= room);
                    if let Some(state) = self.ctl(35, k.id).filter(|_| crate::options::on("match_settings")) {
                        state.font = smaller;
                    }
                }
                21 => self.set_text(35, k.id, body.clone()),
                _ => {}
            }
        }
    }

    // ---- drawing ----

    /// The arrow of a lesson at the button that is wanted: it knocks at it.
    fn draw_arrow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, sets: &mut Sets, batch: &mut Batch) {
        let Some([x, y]) = self.script.marker else { return };
        let image = self.container(ARROW).map_or(0, |c| c.background);
        let Some(s) = sets.get(self.set).filter(|_| image > 0).and_then(|g| cache.get(device, queue, g, image as usize, 0)) else { return };
        let away = if (self.script.age * KNOCKS) as u64 % 2 == 0 { 0.0 } else { 10.0 };
        let y = self.below_the_map(y as f32);
        batch.push(&s, [x as f32 + away, y + away], [255; 4]);
    }

    #[allow(clippy::too_many_arguments)]
    fn panel_bg(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache: &mut SpriteCache,
        sets: &mut Sets,
        batch: &mut Batch,
        white: &SpriteRef,
        container: usize,
        r: [f32; 4],
    ) {
        let bg = self.container(container).map_or(0, |c| c.background);
        let gfx = sets.get(self.set);
        match gfx
            .filter(|_| bg > 0)
            .and_then(|g| cache.get(device, queue, g, bg as usize, 0))
        {
            Some(s) => batch.push(&s, [r[0], r[1]], [255; 4]),
            None => batch.push_rect(white, r, [30, 24, 16, 220]),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_script(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache: &mut SpriteCache,
        sets: &mut Sets,
        batch: &mut Batch,
        white: &SpriteRef,
    ) {
        // clock
        // (the bar has one of its own, and so have the numbers; what a script counts down stays)
        let clock = self.script.clock.filter(|&target| target != 0 || !(self.glance.has_clock() || self.pulse_tells_time()));
        if let Some(target) = clock {
            let r = self.clock_rect();
            let now = game_seconds(self.script.tick);
            let (text, font) = if target == 0 {
                (hms(now), 6)
            } else {
                let left = (target as i64 - now).max(0);
                if left < 60 {
                    (left.to_string(), 13)
                } else {
                    (hms(left), 6)
                }
            };
            batch.push_rect(white, r, [0, 0, 0, 128]);
            self.text.draw(
                device,
                queue,
                &mut cache.atlas,
                batch,
                &text,
                font,
                r,
                crate::text::Align::Center,
                true,
                false,
            );
        }
        // how fast it runs, beside the clock or in its place
        if let Some(text) = &self.script.speed {
            let [x, y, w, h] = self.clock_rect();
            let wide = (self.text.line_width(text, 6) + 14.0).ceil();
            let right = if clock.is_some() { x - 2.0 } else { x + w };
            let r = [right - wide, y, wide, h];
            batch.push_rect(white, r, [0, 0, 0, 128]);
            self.text.draw(device, queue, &mut cache.atlas, batch, text, 6, r, crate::text::Align::Center, true, false);
        }
        // the goal of a match, in the same corner
        let mut y = if clock.is_some() || self.script.speed.is_some() { self.clock_rect()[1] + self.clock_rect()[3] } else { self.glance.height() + self.pulse_height() };
        for (n, line) in self.script.goal.clone().into_iter().enumerate() {
            let font = if n == 0 { 6 } else { 9 };
            let text = self.shortened(&line, font, (self.screen.0 as f32 - 220.0).max(120.0));
            let w = self.text.line_width(&text, font) + 12.0;
            let r = [self.screen.0 as f32 - w, y, w, 18.0];
            y += r[3];
            batch.push_rect(white, r, [0, 0, 0, 128]);
            self.text.draw(device, queue, &mut cache.atlas, batch, &text, font, r, crate::text::Align::Center, true, false);
        }
        self.draw_arrow(device, queue, cache, sets, batch);
        self.draw_peace(device, queue, cache, batch, white);
        self.draw_ahead((device, queue), cache, sets, batch, white);
        // win/loss banner
        if let Some(text) = self.script.banner.clone() {
            let r = self.banner_rect();
            self.panel_bg(device, queue, cache, sets, batch, white, 72, r);
            self.text.draw(
                device,
                queue,
                &mut cache.atlas,
                batch,
                &text,
                1,
                r,
                crate::text::Align::Center,
                true,
                false,
            );
        }
        // (over the messages, or over what leads to them)
        let icon = || self.container(59).filter(|_| self.is_open(59)).map(|c| f32::from(c.y));
        let messages = self.messages_top().or_else(icon).unwrap_or(f32::INFINITY);
        let tutorial = if self.tutorial_shown() { self.tutorial_rect()[1] } else { f32::INFINITY };
        let bottom = tutorial.min(messages).min(self.screen.1 as f32);
        self.draw_asked(device, queue, cache, batch, white, bottom);
        // tutorial window: a dither over the view, the main text (font 11)
        // in the top 68 px, the second line (font 14, light blue) below; red
        // (13) under the mouse; wrapped, cut at the bottom
        if self.tutorial_shown() {
            let (r, k) = (self.tutorial_rect(), self.lesson_letters());
            // (every second point black in the original: as dark as that to the eye, and even)
            batch.push_rect(white, r, [0, 0, 0, 180]);
            let (px, py) = self.pointer;
            // (a finger that is gone points at nothing)
            let mouse = !self.touch;
            let over = |y0: f32, h: f32| mouse && px >= r[0] + 1.0 && px < r[0] + r[2] && py >= y0 && py < y0 + h;
            for (i, t) in [0, 1].map(|i| self.script.lesson_line(i)).iter().enumerate() {
                let (y0, h, font) = if i == 0 { (r[1], 68.0 * k, 11) } else { (r[1] + 68.0 * k, 30.0 * k, 14) };
                let font = if over(y0, h) { 13 } else { font };
                let lh = crate::text::TextRenderer::line_height(font) * k;
                let lines = self.wrap_lines(device, queue, cache, t, font, (r[2] - 1.0 - 4.0) / k);
                for (n, l) in lines.iter().enumerate() {
                    let y = y0 + n as f32 * lh;
                    if y + lh > y0 + h {
                        break;
                    }
                    self.text.draw_scaled(
                        device,
                        queue,
                        &mut cache.atlas,
                        batch,
                        l,
                        font,
                        [r[0] + 3.0, y, r[2] - 5.0, lh],
                        crate::text::Align::Left,
                        false,
                        k,
                    );
                }
            }
        }
    }

    /// Word-wrap `s` at `w` pixels.
    pub(super) fn wrap_lines(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache: &mut SpriteCache,
        s: &str,
        font: u8,
        w: f32,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        for para in s.replace("\r\n", "\n").split('\n') {
            let mut cur = String::new();
            for word in para.split(' ') {
                let cand = if cur.is_empty() {
                    word.to_string()
                } else {
                    format!("{cur} {word}")
                };
                if !cur.is_empty()
                    && self
                        .text
                        .width(device, queue, &mut cache.atlas, &cand, font)
                        > w
                {
                    lines.push(std::mem::take(&mut cur));
                    cur = word.to_string();
                } else {
                    cur = cand;
                }
            }
            lines.push(cur);
        }
        lines
    }
}

impl ScriptUi {
    /// The window of a lesson was pressed, on its second line (`below`) or the text above it. A finger
    /// goes on wherever it is while the second line only says so.
    fn goes_on(&self, below: bool) -> bool {
        below || self.finger > 0.0 && ["TUT_NEXT", "TUT_01_SPACE_NEXT"].contains(&&*self.tutorial_names[1])
    }

    /// A line of a lesson's window: what the game says, or for a finger what it has to do where the
    /// game speaks of the mouse and of keys.
    fn lesson_line(&self, i: usize) -> String {
        let own = if self.finger > 0.0 && !self.tutorial[i].is_empty() { for_fingers(&self.tutorial_names[i]) } else { None };
        own.unwrap_or_else(|| self.tutorial[i].clone())
    }
}

/// The texts of the lessons that speak of mouse and keyboard, for whoever has none.
fn for_fingers(name: &str) -> Option<String> {
    Some(match name {
        "TUT_01_002_R" => tr!("lesson-lost"),
        "TUT_01_004_R" => tr!("lesson-leave"),
        "TUT_01_005_R" => tr!("lesson-move"),
        "TUT_01_006_N" => tr!("lesson-zoom"),
        "TUT_01_006_R" => tr!("lesson-practise"),
        "TUT_01_009_N" => tr!("lesson-woodcutter"),
        "TUT_01_013_N" => tr!("lesson-sawmill"),
        "TUT_01_SPACE_NEXT" => tr!("lesson-next"),
        "TUT_02_011_R" => tr!("lesson-box"),
        "TUT_02_011_N" => tr!("lesson-box-end"),
        "TUT_02_012_R" => tr!("lesson-send"),
        "TUT_04_005_N" => tr!("lesson-geologists"),
        "TUT_04_007_R" => tr!("lesson-signs"),
        "TUT_05_012_R" => tr!("lesson-pioneers"),
        "TUT_06_012_R" => tr!("lesson-colony"),
        "TUT_07_014_R" => tr!("lesson-spell"),
        "TUT_08_005_R" => tr!("lesson-tower"),
        "TUT_11_004_R" => tr!("lesson-gardeners"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_formats::guidat::{Container, Control};

    /// Messages stay as long and the letter lights up as softly, however many pictures there are.
    #[test]
    fn the_log_goes_by_time() {
        for rate in [14.0, 60.0, 143.0] {
            let mut log = ScriptUi::default();
            let gone: i32 = (0..(rate * 40.1) as u32).map(|_| log.goes_on(1.0 / rate)).sum();
            assert_eq!(gone, MSG_TTL, "{rate}");
            log.goes_on(3600.0);
            assert!(log.age < 41.0);
        }
        // dark, lit, dark, lit for good, and never at once
        let at = |swells: f64| (glow(swells * SWELL) * 100.0).round();
        assert_eq!([0.0, 1.0, 2.0, 3.0, 4.0, 900.0].map(at), [0.0, 100.0, 0.0, 100.0, 100.0, 100.0]);
        assert!((0..100).all(|n| (glow(f64::from(n) / 30.0) - glow(f64::from(n + 1) / 30.0)).abs() < 0.1));
        // one that is lit does not jump
        let mut log = ScriptUi::default();
        log.light();
        assert!(log.blink && glow(log.age - log.lit) < 0.01);
        for _ in 0..20 {
            log.goes_on(0.25);
        }
        log.light();
        assert!(glow(log.age - log.lit) > 0.99);
    }

    /// The letters of a lesson are larger on a phone, not on a tablet, and they always have the room.
    #[test]
    fn lessons_can_be_read_on_a_phone() {
        // (a phone of 6 inches and 1080 lines, a tablet of 11 inches and 1600)
        assert!((1.5..=1.6).contains(&letters_for(79.0, 1200)));
        assert_eq!(letters_for(35.0, 960), 1.0);
        assert_eq!(letters_for(0.0, 1920), 1.0);
        for screen in [400, 600, 800, 1333] {
            let k = letters_for(200.0, screen);
            assert!(k == 1.0 || (screen as f32 - 209.0) / k >= LESSON_LEAST - 0.01, "{screen}: {k}");
        }
    }

    /// A tap on the text goes on where the line below says so, and begins a task again. The mouse has
    /// two places for that, as in the original.
    #[test]
    fn a_finger_goes_on_wherever_it_is() {
        let window = |finger, below: &str| ScriptUi { finger, tutorial_names: ["TUT_01_002_R".into(), below.into()], tutorial: ["a".into(), "b".into()], ..Default::default() };
        for (finger, below, above) in [(40.0, "TUT_NEXT", true), (40.0, "TUT_01_SPACE_NEXT", true), (40.0, "TUT_01_009_N", false), (40.0, "TUT_END", false), (0.0, "TUT_NEXT", false)] {
            let w = window(finger, below);
            assert_eq!((w.goes_on(false), w.goes_on(true)), (above, true), "{finger} {below}");
        }
        // what the game says stays for a mouse, and an empty line stays empty
        assert_eq!([window(0.0, "").lesson_line(0), window(0.0, "TUT_01_SPACE_NEXT").lesson_line(1)], ["a", "b"]);
        assert_ne!(window(40.0, "").lesson_line(0), "a");
        assert_eq!(ScriptUi { finger: 40.0, tutorial_names: ["TUT_01_002_R".into(), String::new()], ..Default::default() }.lesson_line(0), "");
    }

    /// No lesson tells a finger of mouse buttons, and what it tells instead has room on a phone (with
    /// the installed game only).
    #[test]
    fn lessons_do_not_speak_of_the_mouse_on_a_phone() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let ui = Ui::new(&dir, 0, rules.names()).unwrap();
        let texts = ui.texts.as_ref().unwrap();
        let mut told = 0;
        for lesson in 1..=12 {
            for step in 0..40 {
                for kind in ["R", "N"] {
                    let name = format!("TUT_{lesson:02}_{step:03}_{kind}");
                    let Some(t) = texts.by_name(&name).map(str::to_lowercase) else { continue };
                    let mouse = ["mouse", "right-click", "left-click", "space bar", "f12", "maustaste", "mausklick", "leertaste"].iter().any(|w| t.contains(w));
                    if let Some(own) = for_fingers(&name) {
                        assert!(own.chars().count() < 200, "{name}");
                        told += 1;
                    } else if mouse {
                        // (these say "select it", with the mouse only in brackets)
                        assert!(["TUT_04_020_N", "TUT_05_008_R", "TUT_06_004_R"].contains(&&*name), "{name}: {t}");
                    }
                }
            }
        }
        assert!(told >= 17, "{told}");
    }

    /// Wherever a lesson puts its arrow there is a button, also below a larger map (with the
    /// installed game only).
    #[test]
    fn the_arrow_is_at_a_button() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        for high in [768, 1080] {
            ui.screen = (1920, high);
            ui.fit_window();
            let mut arrows = 0;
            for lesson in 1..=12 {
                let names = [format!("Script/Tutorial{lesson:02}.txt"), format!("Script/tutorial{lesson:02}.txt")];
                let text = names.iter().find_map(|n| std::fs::read(dir.join(n)).ok()).unwrap();
                let text = String::from_utf8_lossy(&text).into_owned();
                for line in text.lines().filter(|l| !l.trim_start().starts_with("--")) {
                    let Some((_, at)) = line.split_once("SetMarker(") else { continue };
                    let mut at = at.split([',', ')']).map_while(|n| n.trim().parse::<f32>().ok());
                    let (Some(x), Some(y)) = (at.next(), at.next()) else { continue };
                    // (it points up and to the left, and twice it is below the last row)
                    let (x, y) = (x - 5.0, ui.below_the_map(y) - 14.0);
                    let inside = |c: &Container, k: &Control| {
                        let (l, t) = (f32::from(c.x) + f32::from(k.x), f32::from(c.y) + f32::from(k.y));
                        x >= l && x < l + f32::from(k.width) && y + 9.0 >= t && y < t + f32::from(k.height)
                    };
                    let button = ui.dat.containers.iter().flatten().any(|c| c.controls.iter().any(|k| !matches!(k.kind, 4 | 6) && inside(c, k)));
                    assert!(button, "lesson {lesson}, {high} high: no button at {x},{y}");
                    arrows += 1;
                }
            }
            assert!(arrows > 60, "{arrows}");
        }
    }
}
