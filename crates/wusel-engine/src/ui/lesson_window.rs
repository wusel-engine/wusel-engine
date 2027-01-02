// SPDX-License-Identifier: GPL-3.0-or-later

//! The window of a lesson of Settlers IV (option `lesson_window`): what to do now in large letters,
//! below it why and how, and buttons with words for everything one can do there. It has the frame
//! of the side panel. It stands at the upper right, beside the buttons for fingers, and goes to
//! another corner if it is over the place the lesson speaks of; it can be pulled elsewhere, and
//! folds up to the line that says what to do.
//!
//! It only shows what the script says: nothing in the match knows of it. What it needs is a text, a
//! task and a place, so that the tasks of a mission could stand in it as well.

use super::edges::WIDTH as PANEL_WIDTH;
use super::signs::{self, Sign};
use super::{Ui, UiEvent, tables};
use crate::objects::SpriteCache;
use crate::sprite::{Batch, SpriteRef};
use crate::text::{Align, TextRenderer};
use std::time::{Duration, Instant};
use wusel_game::screen::News;

/// Letters: the head, the task, the explanation, a button.
const HEAD: u8 = 11;
const TASK: u8 = 19;
const TEXT: u8 = 9;
const NAME: u8 = 11;
/// So many times as large as its letters are the task is.
const LARGE: f32 = 1.25;
/// Its letters are at most so many times as large as the original's for a mouse.
const MOST: f32 = 1.2;
/// So many lines of explanation have room at least where one only reads: the button to go on
/// stays where it is from one text to the next.
const LINES: usize = 3;
/// How wide it is, for letters of the original's size, and how much of the view at most.
const WIDE: f32 = 440.0;
const PART: f32 = 0.5;
/// The frame: on the left and above, and on the right, where it has a shadow.
const RIM: f32 = 8.0;
const RIGHT: f32 = 14.0;
/// From the frame to what is in it, and between two parts of it.
const ROOM: f32 = 10.0;
const GAP: f32 = 8.0;
/// From the edge of the view.
const AWAY: f32 = 8.0;
/// The first line, a button, and what a button has on both sides of its words.
const LINE: f32 = 26.0;
const BUTTON: f32 = 28.0;
const BESIDE: f32 = 12.0;
/// So much around a place must be free.
const FREE: f32 = 46.0;
/// So long it is over the place before it goes away: whoever moves the view goes past it.
const PATIENCE: Duration = Duration::from_millis(500);
/// So long a task that is done stays there with its tick, and so long a button is shown.
const PRAISE: Duration = Duration::from_secs(4);
const SHOWN: Duration = Duration::from_millis(2700);
/// So long the script may say nothing before "Go on" makes way for words.
const DEAF: Duration = Duration::from_millis(600);
/// A step further, among the sounds of the interface.
const DONE: u16 = 4;

/// Its place is where the group goes later: the group itself is what the script shows if it is asked.
const GROUP: &str = "TUT_02_011_N";
/// The first text about the place for a house.
const PLACING: &str = "01-010";
/// The script says these where it only waits until somebody has read the text, and at the end.
const GO_ON: [&str; 2] = ["TUT_NEXT", "TUT_01_SPACE_NEXT"];
const END: &str = "TUT_END";
/// It waits here as well, but the second text stays what it was.
const PAUSE: &str = "TUT_08_024_R";

/// Our own words in place of a text of the original: some speak of its two lines, and many of the
/// mouse. `None`: it is as good here.
pub(super) fn own_words(name: &str, window: bool, touch: bool) -> Option<String> {
    let (id, kind) = name.strip_prefix("TUT_")?.rsplit_once('_')?;
    let id = match kind {
        // (that is its second line, which the window has a button for)
        "NEXT" => "next".to_string(),
        "N" => id.replace('_', "-") + "-n",
        _ => id.replace('_', "-"),
    };
    // (of the two taps that build a house there is only one without the preview)
    let touch = touch && (id != PLACING || crate::options::on("placement_preview"));
    let ways = [(window, "window"), (touch, "fingers")];
    ways.into_iter().filter(|w| w.0).map(|(_, way)| format!("lesson-{way}-{id}")).find(|key| crate::tr::has(key)).map(|key| crate::tr::text(&key))
}

/// Our words are in the language of the game's texts, too.
fn same_language() -> bool {
    let n = crate::settings::language().0;
    n == 0 || crate::tr::tag_for(n) != "en"
}

fn is_wanted() -> bool {
    crate::options::on("lesson_window")
}

/// What the script says: an explanation and a task, each with the name of its text.
#[derive(Debug, Clone, Default, PartialEq)]
struct Step {
    names: [String; 2],
    texts: [String; 2],
}

impl Step {
    fn waits(&self) -> bool {
        GO_ON.contains(&self.names[1].as_str()) || self.names[0] == PAUSE
    }

    fn is_end(&self) -> bool {
        self.names[1] == END
    }

    /// There is something to do, not only to read.
    fn task(&self) -> Option<&str> {
        (!self.waits() && !self.is_end() && !self.texts[1].is_empty()).then_some(self.texts[1].as_str())
    }
}

/// Where somebody goes from a lesson that is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Next,
    Again,
    Menu,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Press {
    /// Nothing but the window: it can be pulled there.
    Pull,
    Fold,
    /// The script goes on.
    Next,
    /// It would not yet: words in the place of that button.
    Wait,
    /// To older texts, and to newer ones.
    Back(bool),
    /// The script says it again, and shows the view it speaks of.
    Again,
    Show,
    Away(Way),
}

/// A corner of the view beside the panel.
const CORNERS: [[bool; 2]; 4] = [[true, false], [true, true], [false, false], [false, true]];

#[derive(Default)]
pub struct LessonWindow {
    /// Number of the lesson, and how many there are.
    pub lesson: Option<(usize, usize)>,
    /// It is won: only then the script lets go.
    pub won: bool,
    said: Vec<Step>,
    /// So many texts before the last one are shown.
    back: usize,
    folded: bool,
    corner: usize,
    /// Where somebody has pulled it, and how far its corner is from the pointer while it is pulled.
    at: Option<[f32; 2]>,
    pulled: Option<[f32; 2]>,
    /// Since when it is over the place.
    over: Option<Instant>,
    /// The name and the words of a task, and when it was done.
    done: Option<(String, String, Instant)>,
    shown: Option<Instant>,
    area: Option<[f32; 4]>,
    drawn: Vec<([f32; 4], Press)>,
    /// Where the place is on the screen, if it is in the view.
    pub place: Option<[f32; 2]>,
    /// Since when the script would not go on if it were asked.
    deaf: Option<Instant>,
    /// This task has had a place. Once it has none any more a house is being built there.
    placed: bool,
    /// The buttons that open the page of the panel the script speaks of.
    pages: Vec<(i32, i32)>,
    /// The arrow of this task, also when the script has taken it away because a hand has turned to
    /// another page; and whether that has just happened.
    arrow: Option<[i32; 2]>,
    turned: bool,
    /// The arrow in the panel, and the place, in the size and the direction they were drawn in.
    signs: std::collections::HashMap<(Mark, u32), SpriteRef>,
}

impl LessonWindow {
    /// The script says something else. True if a task is done by it.
    fn hear(&mut self, now: Step) -> bool {
        if now.texts.iter().all(String::is_empty) || self.said.last() == Some(&now) {
            return false;
        }
        let known = self.said.contains(&now);
        let before = self.said.last().and_then(|s| Some((s.names[1].clone(), s.task()?.to_string(), s.names[1] != now.names[1])));
        self.said.push(now);
        (self.back, self.placed) = (0, false);
        // (one half of it may come before the other: the same task with another explanation, and
        // whoever is sent back has done nothing)
        match before {
            Some((name, task, true)) if !known => {
                self.done = Some((name, task, Instant::now()));
                true
            }
            _ => false,
        }
    }

    /// The script sets its arrow, or takes it away. Its task may still be the same then.
    fn points(&mut self, at: Option<[i32; 2]>) {
        if at.is_some() || !self.turned {
            self.arrow = at;
        }
        self.turned = false;
    }

    /// The script goes on if somebody asks for it, or not.
    pub fn listens(&mut self, yes: bool) {
        if yes { self.deaf = None } else { self.deaf.get_or_insert_with(Instant::now); }
    }

    /// It has not listened for a while. (Between two steps that is so for a moment, too.)
    fn waits(&self) -> bool {
        self.deaf.is_some_and(|since| since.elapsed() > DEAF)
    }

    /// Another match, or another moment of it.
    pub fn begin(&mut self, lesson: Option<(usize, usize)>) {
        let folded = self.folded;
        let (at, corner) = (self.at, self.corner);
        *self = LessonWindow { lesson, folded, at, corner, signs: std::mem::take(&mut self.signs), ..Default::default() };
    }
}

fn inside([x, y, w, h]: [f32; 4], (px, py): (f32, f32)) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

/// Whether a window there is over a place, or so near that one does not see what is around it.
fn hides([x, y, w, h]: [f32; 4], [px, py]: [f32; 2]) -> bool {
    inside([x - FREE, y - FREE, w + 2.0 * FREE, h + 2.0 * FREE], (px, py))
}

/// The corner to stand in: the one it is in, unless it is over the place there and another one is not.
fn corner(view: [f32; 4], size: [f32; 2], place: Option<[f32; 2]>, now: usize) -> usize {
    let free = |n: &usize| place.is_none_or(|p| !hides(in_corner(view, size, *n), p));
    std::iter::once(now).chain(0..CORNERS.len()).find(free).unwrap_or(now)
}

fn in_corner([x0, y0, x1, y1]: [f32; 4], [w, h]: [f32; 2], n: usize) -> [f32; 4] {
    let [right, below] = CORNERS[n % CORNERS.len()];
    let x = if right { x1 - w - AWAY } else { x0 + AWAY };
    let y = if below { y1 - h - AWAY } else { y0 + AWAY };
    [x.max(x0).round(), y.max(y0).round(), w, h]
}

impl Ui {
    /// The lesson has its window, and something is in it.
    pub(crate) fn has_lesson_window(&self) -> bool {
        is_wanted() && self.script.tutorial_game && self.script.tutorial.iter().any(|t| !t.is_empty())
    }

    /// What stands there of one of the two texts of a lesson.
    pub(super) fn lesson_text(&self, name: &str, text: &str) -> String {
        let own = || own_words(name, self.has_lesson_window(), self.touch || self.script.finger > 0.0);
        (!text.is_empty() && same_language()).then(own).flatten().unwrap_or_else(|| text.to_string())
    }

    /// Somebody takes hold of the window with a finger, which moves the land everywhere else.
    pub(crate) fn lesson_grab(&mut self, x: f32, y: f32) -> bool {
        let Some(a) = self.lesson_area().filter(|a| self.touch && inside(*a, (x, y))) else { return false };
        self.lesson.pulled = Some([a[0] - x, a[1] - y]);
        true
    }

    /// It is won, and the window says so and asks where to go.
    pub(crate) fn lesson_tells_the_end(&self) -> bool {
        self.lesson.won && self.has_lesson_window()
    }

    pub(super) fn lesson_covers(&self, x: f32, y: f32) -> bool {
        self.has_lesson_window() && (self.lesson.pulled.is_some() || self.lesson.area.is_some_and(|a| inside(a, (x, y))))
    }

    /// Where it is, as x, y, width and height.
    pub(crate) fn lesson_area(&self) -> Option<[f32; 4]> {
        self.lesson.area.filter(|_| self.has_lesson_window())
    }

    /// The part of the screen it may be in: beside the panel, below what is at the upper edge, and
    /// beside the buttons for fingers.
    fn lesson_room(&self) -> [f32; 4] {
        let mut right = self.corner_right();
        if let Some(help) = self.help_at.filter(|_| self.touch) {
            right = right.min(help[0] as f32);
        }
        let left = self.lesson_left();
        [left, self.corner_below(), right.max(left + 100.0), self.screen.1 as f32]
    }

    /// Where the land begins beside the panel, also beside a larger small map.
    fn lesson_left(&self) -> f32 {
        PANEL_WIDTH.max(self.map_shape().w as f32).min(self.screen.0 as f32 / 2.0)
    }

    pub(super) fn lesson_press(&mut self, x: f32, y: f32) -> Option<UiEvent> {
        let press = self.lesson.drawn.iter().rev().find(|(at, _)| inside(*at, (x, y))).map(|(_, p)| *p)?;
        match press {
            Press::Pull => {
                self.lesson.pulled = self.lesson.area.map(|a| [a[0] - x, a[1] - y]);
                return Some(UiEvent::Nothing);
            }
            Press::Fold => {
                // (what is to be done now is all that stands there then)
                self.lesson.folded = !self.lesson.folded;
                self.lesson.back = 0;
            }
            Press::Next => return Some(UiEvent::TutorialNext),
            Press::Wait => return Some(UiEvent::Nothing),
            Press::Back(older) => {
                let most = self.lesson.said.len().saturating_sub(1);
                self.lesson.back = if older { (self.lesson.back + 1).min(most) } else { self.lesson.back.saturating_sub(1) };
            }
            Press::Again => {
                self.lesson.back = 0;
                return Some(UiEvent::TutorialReset);
            }
            Press::Show => {
                if self.script.tutorial_names[1] == GROUP {
                    return Some(UiEvent::TutorialReset);
                }
                self.lesson.shown = Some(Instant::now());
                self.lesson_page();
                if let Some(p) = self.script.world_cursor {
                    return Some(UiEvent::GoTo(p));
                }
            }
            Press::Away(way) => return Some(UiEvent::Lesson(way)),
        }
        Some(UiEvent::Clicked)
    }

    /// Which page a button of the panel's second row opens.
    fn page_behind(&self, (dialog, control): (i32, i32)) -> Option<usize> {
        let k = self.container(dialog as usize)?.controls.iter().find(|k| i32::from(k.id) == control)?;
        let name = self.tname(k.tooltip);
        tables::SUB_TABS.iter().find(|t| t.0 == name).map(|t| t.1)
    }

    /// The script turns to a page of the panel.
    pub(crate) fn lesson_turns(&mut self, dialog: i32, control: i32) {
        let button = (dialog, control);
        self.lesson.turned = false;
        if dialog == 0 {
            self.lesson.pages = vec![button];
        } else if self.page_behind(button).is_some() {
            self.lesson.pages.truncate(1);
            self.lesson.pages.push(button);
        }
    }

    /// The script points at something in the panel, or no longer.
    pub(crate) fn lesson_points(&mut self, at: Option<[i32; 2]>) {
        self.script.marker = at;
        self.lesson.points(at);
    }

    /// A hand turns to a page of the panel: the script takes its arrow away.
    pub(super) fn hand_turns(&mut self) {
        self.script.news.push(News::Button(0));
        self.lesson.turned = true;
    }

    /// Back to that page if there is an arrow in it, and the arrow as well: a tap on the new house,
    /// for example, has another page in its place.
    fn lesson_page(&mut self) {
        let page = self.lesson.pages.last().and_then(|b| self.page_behind(*b));
        let (Some(arrow), Some(page)) = (self.script.marker.or(self.lesson.arrow), page) else { return };
        if !self.is_open(page) {
            for (dialog, control) in self.lesson.pages.clone() {
                let _ = self.press_control(dialog, control);
            }
            // (as when the script does it: the arrow stays)
            self.script.news.retain(|n| *n != News::Button(0));
        }
        self.lesson_points(Some(arrow));
    }

    /// The pointer moves: whoever has hold of the window pulls it along.
    pub(super) fn lesson_pulled(&mut self, x: f32, y: f32) {
        if let Some([dx, dy]) = self.lesson.pulled {
            self.lesson.at = Some([x + dx, y + dy]);
        }
    }

    pub(crate) fn lesson_let_go(&mut self) {
        self.lesson.pulled = None;
    }

    /// The words of the key that does the same as a button.
    fn with_key(&self, name: String) -> String {
        if self.touch { name } else { tr!("lesson-key", name = name.as_str()) }
    }

    pub(super) fn draw_lesson(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, white: &SpriteRef) {
        self.lesson.drawn.clear();
        if !self.has_lesson_window() {
            self.lesson.area = None;
            return;
        }
        let now = Step { names: self.script.tutorial_names.clone(), texts: self.script.tutorial.clone() };
        let steps = self.lesson.said.len();
        let done = self.lesson.hear(now);
        if self.lesson.said.len() > steps && self.script.marker.is_none() {
            // (the one of the step before)
            self.lesson.arrow = None;
        }
        if done {
            self.script.sounds.push(DONE);
        }
        self.lesson.placed |= self.script.world_cursor.is_some();
        self.lesson.done.take_if(|(_, _, since)| since.elapsed() > PRAISE);
        let back = self.lesson.back.min(self.lesson.said.len().saturating_sub(1));
        let Some(mut step) = self.lesson.said.iter().nth_back(back).cloned() else { return };
        for n in 0..2 {
            step.texts[n] = self.lesson_text(&step.names[n], &step.texts[n]);
        }
        let ended = back == 0 && (step.is_end() || self.lesson.won);

        // (as large as for a finger, or a little larger where there is much room)
        let k = self.lesson_letters().max((self.screen.1 as f32 / 900.0).clamp(1.0, MOST));
        let view = self.lesson_room();
        let wide = (WIDE * k).min(((view[2] - view[0]) * PART).max(300.0)).min(view[2] - view[0] - 2.0 * AWAY).round();
        let inner = wide - RIM - RIGHT - 2.0 * ROOM;
        // a finger needs more room than a line
        let finger = |high: f32| (high * k).max(if self.touch { 0.5 * self.script.finger } else { 0.0 }).round();
        let (line, button) = (finger(LINE), finger(BUTTON));

        // what is in it, from above
        let folded = self.lesson.folded;
        let done = self.lesson.done.as_ref().filter(|_| back == 0).map(|(name, task, _)| self.lesson_text(name, task));
        let large = k * LARGE;
        let task = if ended { Some(tr!("lesson-done")) } else { step.task().map(str::to_string) };
        let mut head = match self.lesson.lesson {
            Some((n, of)) => tr!("lesson-number", n = n, of = of),
            None => String::new(),
        };
        if back > 0 {
            head = tr!("lesson-before", head = head.as_str());
        }
        let mut lines = |ui: &mut Ui, text: &str, font: u8, k: f32| {
            let rows = if text.is_empty() { Vec::new() } else { ui.wrap_lines(gpu.0, gpu.1, cache, text, font, inner / k) };
            (rows, TextRenderer::line_height(font) * k * 1.12)
        };
        let (task, task_line) = task.as_deref().map_or((Vec::new(), 0.0), |t| lines(self, t, TASK, large));
        let (text, text_line) = lines(self, &step.texts[0], TEXT, k);

        let reads = if step.waits() && !ended { LINES } else { 0 };

        // the buttons, in rows
        let mut buttons: Vec<(Press, String, bool)> = Vec::new();
        let go_on = self.with_key(tr!("lesson-go-on"));
        if ended {
            if self.lesson.lesson.is_some_and(|(n, of)| n < of) {
                buttons.push((Press::Away(Way::Next), tr!("lesson-next-one"), true));
            }
            buttons.push((Press::Away(Way::Again), tr!("lesson-again"), false));
            buttons.push((Press::Away(Way::Menu), tr!("lesson-menu"), false));
        } else {
            if back > 0 {
                buttons.push((Press::Back(false), tr!("lesson-newer"), true));
            } else if step.waits() {
                let waits = self.lesson.waits();
                buttons.push(if waits { (Press::Wait, tr!("lesson-wait"), false) } else { (Press::Next, go_on.clone(), true) });
            } else if self.script.marker.or(self.lesson.arrow).is_some() || self.script.world_cursor.is_some() {
                buttons.push((Press::Show, tr!("lesson-show"), true));
            } else if self.lesson.placed {
                buttons.push((Press::Wait, tr!("lesson-wait"), false));
            }
            if back + 1 < self.lesson.said.len() {
                buttons.push((Press::Back(true), tr!("lesson-back"), false));
            }
            if back == 0 {
                buttons.push((Press::Again, tr!("lesson-say-again"), false));
            }
        }
        let gap = GAP * k;
        let mut rows: Vec<Vec<(Press, String, bool, f32)>> = vec![Vec::new()];
        let mut used = 0.0;
        for (press, name, first) in buttons {
            let mut long = self.text.line_width(&name, NAME);
            // (the others stay where they are when it goes on)
            if matches!(press, Press::Next | Press::Wait) {
                long = long.max(self.text.line_width(&go_on, NAME)).max(self.text.line_width(&tr!("lesson-wait"), NAME));
            }
            let long = (long * k + 2.0 * BESIDE * k).ceil().min(inner);
            if used > 0.0 && used + gap + long > inner {
                rows.push(Vec::new());
                used = 0.0;
            }
            used += long + if used > 0.0 { gap } else { 0.0 };
            rows.last_mut().unwrap().push((press, name, first, long));
        }

        let mut high = RIM + ROOM / 2.0 + line;
        if !folded {
            for (n, each) in [(task.len(), task_line), (reads.max(text.len()), text_line)] {
                high += if n > 0 { n as f32 * each + gap } else { 0.0 };
            }
            high += rows.len() as f32 * (button + gap) + gap / 2.0;
        }
        let high = (high + ROOM / 2.0 + RIM).round();

        // where
        let place = self.lesson.place.filter(|_| self.lesson.pulled.is_none());
        let size = [wide, high];
        let kept = |[x, y]: [f32; 2]| [x.min(view[2] - wide).max(view[0]).round(), y.min(view[3] - high).max(0.0).round(), wide, high];
        let mut area = self.lesson.at.map_or_else(|| in_corner(view, size, self.lesson.corner), kept);
        if place.is_some_and(|p| hides(area, p)) {
            if self.lesson.over.get_or_insert_with(Instant::now).elapsed() >= PATIENCE {
                self.lesson.over = None;
                let to = corner(view, size, place, self.lesson.corner);
                if place.is_none_or(|p| !hides(in_corner(view, size, to), p)) {
                    (self.lesson.corner, self.lesson.at) = (to, None);
                    area = in_corner(view, size, to);
                }
            }
        } else {
            self.lesson.over = None;
        }
        self.lesson.area = Some(area);

        self.draw_sign(gpu, cache, batch, area, super::flat::ALL);
        let [x, y, ..] = area;
        self.lesson.drawn.push((area, Press::Pull));
        let left = x + RIM + ROOM;
        let mut top = y + RIM + ROOM / 2.0;

        // the first line: which lesson, or what to do if that is all there is; how it folds up
        let side = (18.0 * k).round();
        let fold = [x + wide - RIGHT - line.max(side + 8.0), top, line.max(side + 8.0), line];
        let room = fold[0] - left - gap;
        let over = |at: [f32; 4], ui: &Ui| !ui.touch && inside(at, ui.pointer);
        let sign = if folded { Sign::Down } else { Sign::Up };
        let coat = super::flat::coat();
        let colour = if over(fold, self) { coat.sign_lit } else { coat.sign_ink };
        self.signs.draw(gpu, cache, batch, sign, colour, [fold[0] + (fold[2] - side) / 2.0, top + (line - side) / 2.0, side, side]);
        // (what is to be done is yellow in the original's letters)
        let task_colour = coat.ours.then_some(coat.mark);
        if folded {
            let all = if ended { tr!("lesson-done") } else { step.task().unwrap_or(&step.texts[0]).to_string() };
            let short = self.shortened(&all, TASK, room / k);
            self.text.instead = task_colour;
            self.text.draw_scaled(gpu.0, gpu.1, &mut cache.atlas, batch, &short, TASK, [left, top, room, line], Align::Left, true, k);
            self.text.instead = None;
            self.lesson.drawn.push(([x, y, wide, high], Press::Fold));
            return;
        }
        self.lesson.drawn.push((fold, Press::Fold));
        // (what has just been done stands there for a moment)
        let mut at = [left, top, room, line];
        if let Some(done) = done {
            self.signs.draw(gpu, cache, batch, Sign::Done, signs::GREEN, [left, top + (line - side) / 2.0, side, side]);
            (at[0], at[2]) = (left + side + gap, room - side - gap);
            head = self.shortened(&done, HEAD, at[2] / k);
        }
        self.text.draw_scaled(gpu.0, gpu.1, &mut cache.atlas, batch, &head, HEAD, at, Align::Left, true, k);
        top += line;
        batch.push_rect(white, [left, top - 2.0, inner, 1.0], coat.around);
        top += gap / 2.0;

        let mut write = |ui: &mut Ui, rows: &[String], each: f32, font: u8, k: f32, top: &mut f32| {
            for row in rows {
                ui.text.draw_scaled(gpu.0, gpu.1, &mut cache.atlas, batch, row, font, [left, top.round(), inner, each], Align::Left, false, k);
                *top += each;
            }
            *top += if rows.is_empty() { 0.0 } else { gap };
        };
        self.text.instead = task_colour;
        write(self, &task, task_line, TASK, large, &mut top);
        self.text.instead = None;
        write(self, &text, text_line, TEXT, k, &mut top);
        top += reads.saturating_sub(text.len()) as f32 * text_line;

        for row in rows {
            let mut from = left;
            for (press, name, first, long) in row {
                let at = [from.round(), top.round(), long, button];
                if press != Press::Wait {
                    self.draw_flat(gpu, cache, batch, at, first, over(at, self));
                }
                self.text.draw_scaled(gpu.0, gpu.1, &mut cache.atlas, batch, &name, NAME, at, Align::Center, true, k);
                self.lesson.drawn.push((at, press));
                from += long + gap;
            }
            top += button + gap;
        }
    }

    /// The button the lesson's arrow is at is shown: a ring closes around it.
    pub(crate) fn draw_lesson_button(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, at: [f32; 2]) {
        self.lesson.shown.take_if(|since| since.elapsed() > SHOWN);
        let Some(since) = self.lesson.shown.filter(|_| self.has_lesson_window()) else { return };
        // (three times, each time from far to near)
        let part = (since.elapsed().as_secs_f32() * 3.0 / SHOWN.as_secs_f32()).fract();
        let wide = 40.0 + 120.0 * (1.0 - part).powi(2);
        self.draw_mark((device, queue), cache, batch, Mark::Ring, at, [wide, wide], 255);
    }

    /// A sign at a place of the land, its middle there: on every ground it has a dark edge.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_mark(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, mark: Mark, [x, y]: [f32; 2], [w, h]: [f32; 2], seen: u8) {
        let side = if w.max(h) > 64.0 { 128 } else { 64 };
        let s = *self.lesson.signs.entry((mark, side)).or_insert_with(|| cache.atlas.add(device, queue, side, side, &mark.picture(side), [0.0; 2]));
        batch.push_rect(&s, [x - w / 2.0, y - h / 2.0, w, h], [255, 255, 255, seen]);
    }
}

/// What shows a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Mark {
    /// Around it.
    Ring,
    /// An arrow, pointing to one of so many directions ([`TURNS`]), from the right on downwards.
    Arrow(u8),
}

pub(crate) const TURNS: u8 = 32;

/// The colours of the marks: within, where the light falls, and around them.
const WITHIN: [f32; 3] = [255.0, 196.0, 32.0];
const LIT: [f32; 3] = [255.0, 246.0, 176.0];
const DARK: [f32; 3] = [30.0, 14.0, 0.0];

impl Mark {
    /// The arrow that points in a direction of the screen.
    pub(crate) fn towards([x, y]: [f32; 2]) -> Mark {
        let turn = y.atan2(x) / std::f32::consts::TAU * f32::from(TURNS);
        Mark::Arrow((turn.round() as i32).rem_euclid(TURNS.into()) as u8)
    }

    /// How far a point is from the shape, negative within it: all of it is between -1 and 1.
    fn from(self, x: f32, y: f32) -> f32 {
        match self {
            Mark::Ring => (x.hypot(y) - 0.8).abs() - 0.09,
            Mark::Arrow(n) => {
                let (sin, cos) = (f32::from(n) / f32::from(TURNS) * std::f32::consts::TAU).sin_cos();
                let (along, across) = (x * cos + y * sin, (y * cos - x * sin).abs());
                // a head with its tip at 0.82, and a shaft
                let head = ((along - 0.82) * 0.66 + across * 0.75).max(-0.02 - along);
                let shaft = (across - 0.24).max(-0.74 - along).max(along - 0.1);
                head.min(shaft)
            }
        }
    }

    fn picture(self, side: u32) -> Vec<u8> {
        let pixel = 2.0 / side as f32;
        let within = |d: f32| (0.5 - d / pixel).clamp(0.0, 1.0);
        let mut out = Vec::with_capacity((side * side * 4) as usize);
        for n in 0..side * side {
            let [x, y] = [n % side, n / side].map(|v| (v as f32 + 0.5) * pixel - 1.0);
            let d = self.from(x, y);
            let (body, light) = (within(d), within(d + 0.07) * (0.5 - 0.7 * y).clamp(0.0, 1.0));
            let c: [f32; 3] = std::array::from_fn(|i| DARK[i] + (WITHIN[i] + (LIT[i] - WITHIN[i]) * light - DARK[i]) * body);
            out.extend([c[0], c[1], c[2], within(d - 0.09) * 255.0].map(|v| v.clamp(0.0, 255.0) as u8));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(text: &str, task: &str) -> Step {
        Step { names: [text, task].map(String::from), texts: [text, task].map(str::to_lowercase) }
    }

    #[test]
    fn a_task_is_done_when_the_next_one_comes() {
        let mut w = LessonWindow::default();
        assert!(!w.hear(Step::default()) && w.said.is_empty());
        assert!(!w.hear(step("A", "TUT_NEXT")));
        assert!(!w.hear(step("B", "BUILD")), "only read");
        assert!(!w.hear(step("B", "BUILD")) && w.said.len() == 2);
        assert!(!w.hear(step("C", "BUILD")), "the same task");
        assert!(w.hear(step("D", "TUT_NEXT")));
        assert_eq!(w.done.as_ref().map(|d| d.1.as_str()), Some("build"));
        // sent back to what was there before
        w.hear(step("E", "CLOSE"));
        assert!(!w.hear(step("B", "BUILD")));
        w.back = 3;
        assert!(w.hear(step("F", "TUT_END")) && w.back == 0);
        assert!(w.said.last().unwrap().is_end() && w.said.last().unwrap().task().is_none());
        w.begin(Some((2, 12)));
        assert!(w.said.is_empty() && w.done.is_none());
    }

    #[test]
    fn the_arrow_is_known_after_a_hand_has_turned_the_page() {
        let mut w = LessonWindow::default();
        w.points(Some([89, 479]));
        for _ in 0..2 {
            // what the script does whenever a hand turns to another page
            w.turned = true;
            w.points(None);
            assert_eq!(w.arrow, Some([89, 479]));
        }
        w.points(None);
        assert_eq!(w.arrow, None, "the task is done");
    }

    #[test]
    fn it_waits_while_the_script_does_not_listen() {
        let mut w = LessonWindow::default();
        w.listens(false);
        assert!(!w.waits(), "only for a moment");
        let long_ago = Instant::now().checked_sub(2 * DEAF).unwrap();
        w.deaf = Some(long_ago);
        w.listens(false);
        assert!(w.waits() && w.deaf == Some(long_ago));
        w.listens(true);
        assert!(!w.waits());
    }

    #[test]
    fn fingers_are_not_told_of_the_mouse() {
        assert_eq!(own_words("TUT_01_005_R", true, false), None);
        assert!(own_words("TUT_01_005_R", false, true).is_some());
        assert!(own_words("TUT_01_006_N", true, true) != own_words("TUT_01_006_R", true, true));
        assert!(own_words("TUT_01_001_R", true, false).is_some() && own_words("TUT_01_001_R", false, true).is_none());
        assert_eq!([own_words("TUT_NEXT", true, true), own_words("GUI_X", true, true), own_words("", true, true)], [None, None, None]);
    }

    #[test]
    fn it_is_never_over_the_place() {
        let (view, size) = ([210.0, 20.0, 1200.0, 540.0], [480.0, 240.0]);
        for x in 0..60 {
            for y in 0..60 {
                let p = [150.0 + 20.0 * x as f32, 10.0 * y as f32];
                for now in 0..4 {
                    let to = corner(view, size, Some(p), now);
                    let at = in_corner(view, size, to);
                    let free = (0..4).any(|n| !hides(in_corner(view, size, n), p));
                    assert!(!free || !hides(at, p), "{p:?} from {now}");
                    assert!(hides(in_corner(view, size, now), p) || to == now, "it went without a reason");
                    assert!(at[0] >= view[0] && at[1] >= view[1] && at[0] + at[2] <= view[2] && at[1] + at[3] <= view[3]);
                }
            }
        }
        assert_eq!(corner(view, size, None, 0), 0);
    }

    #[test]
    fn marks_point_where_they_should() {
        assert_eq!(Mark::towards([1.0, 0.0]), Mark::Arrow(0));
        assert_eq!(Mark::towards([0.0, 1.0]), Mark::Arrow(TURNS / 4));
        assert_eq!(Mark::towards([0.0, -1.0]), Mark::Arrow(TURNS / 4 * 3));
        assert_eq!(Mark::towards([1.0, -0.001]), Mark::Arrow(0));
        for mark in (0..TURNS).map(Mark::Arrow).chain([Mark::Ring]) {
            let edge = (0..256).map(|n| n as f32 / 255.0 * 2.0 - 1.0);
            let near = edge.flat_map(|v| [(v, -1.0), (v, 1.0), (-1.0, v), (1.0, v)]).map(|(x, y)| mark.from(x, y)).fold(f32::MAX, f32::min);
            assert!(near > 0.09, "{mark:?} is cut off: {near}");
            assert_eq!(mark.picture(64).len(), 64 * 64 * 4);
        }
    }
}
