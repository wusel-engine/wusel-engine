// SPDX-License-Identifier: GPL-3.0-or-later

//! The page with the script as a text: colours, words that fit, help, mistakes.

use super::{View, sheet::Go, sheet::Sheet as Text};
use crate::{
    acts::Do,
    desk::{Desk, Out},
    pages::Sheet,
};
use std::{ops::Range, rc::Rc};
use wusel_input::key::{Key, Mods};
use wusel_match::script::{
    Paint,
    hints::{self, About, Hints, Map},
    paints, reference, words,
};
use wusel_ui::{
    node::{Len, Lines, Node, Plot, Popup, Shade, Sign, Tone, Written, column, head, id, note, plot, press, row, scroll, text},
    page::{Body, Items, Page},
    text::cells,
    ui::Grip,
};

/// The name of the text on its page.
const TEXT: &str = "script lines";
/// So many words are offered at once.
const OFFERED: usize = 8;
/// Two presses within this time are one on a whole word, three on the line.
const TWICE: f64 = 0.4;

/// What stands beside the text about the word at the caret.
#[derive(Clone, Debug, Default)]
struct Help {
    title: String,
    says: String,
    example: String,
}

/// The part of a piece of text that is seen: from cell `left` on, so many cells. Answers where it
/// begins.
fn cut(piece: &str, mut cell: usize, left: usize, wide: usize) -> Option<(usize, Rc<str>)> {
    let (mut from, mut out) = (None, String::new());
    for c in piece.chars() {
        if cell >= left && cell < left + wide {
            from.get_or_insert(cell - left);
            out.push(c);
        }
        cell += cells(c);
    }
    from.map(|f| (f, out.into()))
}

/// A list of words at the caret, below it or above.
fn popup(all: Vec<(Rc<str>, Rc<str>, Shade)>, chosen: Option<usize>, caret: (usize, usize), room: (usize, usize)) -> Popup {
    let width = |t: &str| t.chars().map(cells).sum::<usize>();
    let wide = all.iter().map(|a| width(&a.0) + width(&a.1) + 3).max().unwrap_or(0).max(16).min(room.1);
    let row = if caret.0 + 1 + all.len() <= room.0 || caret.0 < all.len() { caret.0 + 1 } else { caret.0 - all.len() };
    Popup { row, cell: caret.1.min(room.1.saturating_sub(wide)), wide, all, chosen }
}

/// The start of a text, with a sign for the rest.
fn short(t: &str, most: usize) -> String {
    match t.char_indices().nth(most) {
        Some((i, _)) => format!("{}…", t[..i].trim_end()),
        None => t.to_string(),
    }
}

/// The lines of a text that are seen, with their colours.
fn seen(t: &Text, search: &str, wrong: &[(usize, bool)], room: (usize, usize)) -> Lines {
    let (top, left) = t.seen();
    let last = (top + room.0 + 1).min(t.len());
    let whole = t.line_at(top).start..t.line_at(last - 1).end;
    let all = paints(t.text());
    let first = all.partition_point(|p| p.0.end <= whole.start);
    let near: Vec<_> = all[first..].iter().take_while(|p| p.0.start < whole.end).collect();
    let (marked, found) = (t.marked(), t.finds(search));
    let (here, caret) = t.spot(t.caret());
    // (as cells of this line; `more`: what goes on in the next line reaches behind its end)
    let part = |line: &Range<usize>, r: &Range<usize>, more: bool| {
        if r.start > line.end || r.end < line.start || r.is_empty() {
            return None;
        }
        let end = t.spot(r.end.min(line.end)).1 + usize::from(more && r.end > line.end);
        let (from, to) = (t.spot(r.start.max(line.start)).1.max(left) - left, end.max(left) - left);
        (to > from).then_some((from, to.min(room.1 + 1)))
    };
    let rows = (top..last).map(|n| {
        let line = t.line_at(n);
        let pieces = near.iter().filter(|p| p.0.start < line.end && p.0.end > line.start).filter_map(|(r, p)| {
            let r = r.start.max(line.start)..r.end.min(line.end);
            let shade = match p {
                Paint::Name if hints::knows(&t.text()[r.clone()]) => Shade::Known,
                Paint::Name => Shade::Plain,
                Paint::Keyword => Shade::Keyword,
                Paint::Text => Shade::Text,
                Paint::Number => Shade::Number,
                Paint::Sign => Shade::Sign,
                Paint::Remark => Shade::Remark,
            };
            let (at, text) = cut(&t.text()[r.clone()], t.spot(r.start).1, left, room.1 + 1)?;
            Some((at, text, shade))
        });
        let written = t.line(n);
        let inner = line.start + written.len() - written.trim_start().len()..line.end;
        Written {
            number: n + 1,
            pieces: pieces.collect(),
            marked: part(&line, &marked, true),
            found: found.iter().filter_map(|r| part(&line, r, false)).collect(),
            wrong: wrong.iter().filter(|w| w.0 == n + 1).filter_map(|w| part(&line, &inner, false).map(|(a, b)| (a, b, w.1))).collect(),
            is_here: n == here,
        }
    });
    let rows = rows.collect();
    let is_seen = (top..last).contains(&here) && caret >= left;
    Lines { rows, caret: is_seen.then(|| (here - top, caret - left)), first: top, all: t.len(), popup: None }
}

impl Desk {
    pub(super) fn text_page(&mut self) -> Page {
        let small = self.small();
        let help = self.word_help();
        let Some(w) = &self.writing else { return Page::default() };
        let room = w.text.room();
        let wrong: Vec<(usize, bool)> = w.mistakes().iter().map(|f| (f.line as usize, f.is_error)).collect();
        let mut lines = seen(&w.text, &w.search, &wrong, room);
        if let (Some(caret), false) = (lines.caret, w.hints.all.is_empty()) {
            let at = w.text.spot(w.hints.at.start).1.max(w.text.seen().1) - w.text.seen().1;
            let all = w.hints.all.iter().skip(w.first).take(OFFERED);
            let all = all.map(|h| {
                let (about, shade) = match h.about {
                    About::Row(r) => (r.takes.to_string(), Shade::Known),
                    About::Thing(t) => (words::say(&t.name, self.words.language()), Shade::Text),
                    About::Lua => (String::new(), Shade::Keyword),
                    _ => (String::new(), Shade::Plain),
                };
                (Rc::from(h.text.as_str()), Rc::from(short(&about, 30)), shade)
            });
            lines.popup = Some(popup(all.collect(), Some(w.chosen - w.first), (caret.0, at), room));
        }
        let mistakes: Vec<(u32, String, bool)> = w.mistakes().iter().map(|f| (f.line, f.text.replace('`', ""), f.is_error)).collect();
        let is_checked = w.checked == Some(w.text.turn());
        let (search, line) = (w.search.clone(), w.text.spot(w.text.caret()).0 as u32 + 1);
        let (can_undo, can_redo) = w.text.steps();

        let says: String = match mistakes.len() {
            _ if !is_checked => String::new(),
            0 => self.words.say("map-script-good"),
            1 => self.words.say("map-script-one-mistake"),
            n => self.words.fill("map-script-mistakes", &[("n", &n.to_string())]),
        };
        let in_line =
            |n: u32, t: &str, words: &crate::words::Words| words.fill("map-script-line-says", &[("n", &n.to_string()), ("text", t)]);
        let told: Vec<(wusel_ui::node::Id, String, bool)> =
            mistakes.iter().take(30).enumerate().map(|(n, m)| (id("mistake").at(n), in_line(m.0, &m.1, &self.words), m.2)).collect();
        for (n, m) in mistakes.iter().take(30).enumerate() {
            self.acts.insert(id("mistake").at(n), Do::ScriptLine(m.0));
        }
        // (on a small screen one line has to do: the mistake here, the word here, any mistake)
        let here = mistakes.iter().find(|m| m.0 == line).map(|m| m.1.clone());
        let one =
            here.or_else(|| help.as_ref().map(|h| if h.says.is_empty() { h.title.clone() } else { format!("{}: {}", h.title, h.says) }));
        let one = one.or_else(|| told.first().map(|t| t.1.clone())).unwrap_or_else(|| says.clone());
        self.does(TEXT, Do::ScriptPoint);
        let lines = Rc::new(lines);
        // the word at the caret, and the mistakes
        let side = move || -> Node {
            let mut side = Vec::new();
            if let Some(h) = &help {
                side.push(text(&h.title).tone(Tone::Accent));
                side.extend((!h.says.is_empty()).then(|| text(&h.says)));
                side.extend((!h.example.is_empty()).then(|| note(&h.example).lines(0)));
            }
            side.extend((!says.is_empty()).then(|| head(&says)));
            for (id, t, is_error) in &told {
                side.push(press(*id, text(t).tone(if *is_error { Tone::Warn } else { Tone::Ink })).wide());
            }
            column(side).gap(14.0).pad(10.0, 6.0).wide()
        };
        let beside = side.clone();
        let main = move |room: &wusel_ui::screen::Room| -> Node {
            let sheet = plot(TEXT, Plot { lines: Some(lines.clone()), ..Plot::default() });
            if !small {
                return sheet.fill();
            }
            if room.w < 1250.0 || room.h < 620.0 {
                return column(vec![sheet.fill(), note(&one).lines(2).wide()]).gap(6.0).fill();
            }
            let side = scroll("script side", beside()).width(Len::Fill(1.0)).tall();
            row(vec![sheet.width(Len::Fill(2.6)).tall(), side]).gap(24.0).fill()
        };

        let mut p = Page::new("script", "script", &self.words.say("map-script")).back(&self.words.say("map-back")).first(TEXT);
        if !small {
            let find = self.does("search", Do::ScriptFind);
            p = p.with("search", Body::Search { id: find, text: search.into(), hint: self.words.say("map-script-find").into() });
        }
        p = p.with("main", Body::Own(Rc::new(main)));
        if !small {
            // (many mistakes, or a long text about a word, are more than there is room for)
            p = p.with("story", Body::Own(Rc::new(move |_| scroll("script side", side()).wide().tall())));
        }
        let mut acts = Vec::new();
        if self.uses_fingers() || self.uses_pad() {
            acts.push(self.small_item("script-line", Sign::Keyboard, Do::Script(View::Line)));
        }
        let mut undo = self.small_item("undo", Sign::Undo, Do::ScriptBack(true));
        undo.locked = !can_undo;
        let mut redo = self.small_item("redo", Sign::Redo, Do::ScriptBack(false));
        redo.locked = !can_redo;
        acts.push(self.small_item("script-try", Sign::Play, Do::Try));
        acts.push(self.small_item("script-rules", Sign::Layers, Do::Script(View::Rules)));
        if small {
            // (the text needs the room: only what can be done now)
            acts.extend([undo, redo].into_iter().filter(|i| !i.locked).take(1));
        } else {
            acts.extend([undo, redo]);
        }
        p.with("act", Body::Items(Items::new("script acts", acts)))
    }

    /// What there is to say about the word at the caret, or about the one that is chosen in the list.
    fn word_help(&self) -> Option<Help> {
        let w = self.writing.as_ref()?;
        let (areas, games) = (self.script_areas(), self.script_games());
        let map = Map { areas: &areas, names: &[], games: &games };
        let about = match w.hints.all.get(w.chosen) {
            Some(h) => Some((h.text.clone(), h.about)),
            None => hints::about(w.text.text(), w.text.caret(), map).map(|(at, a)| (w.text.text()[at].to_string(), a)),
        };
        let (word, about) = about?;
        let language = self.words.language();
        let says = about.says_in(language).replace('`', "");
        Some(match about {
            About::Row(r) => Help { title: reference::written(r), says, example: r.example.into() },
            About::Event(e) => Help { title: e.name().into(), says, example: format!("e.{}", e.fields().join(", e.")) },
            About::Thing(t) => Help { title: format!("\"{}\"", t.name), says: words::say(&t.name, language), example: String::new() },
            About::Field(r) => Help { title: format!("{word}: {}", reference::written(r)), says, example: r.example.into() },
            About::Part(_) => Help { title: word, says, example: String::new() },
            _ => return None,
        })
    }

    /// Words for the caret. `asked`: also where nothing is written yet.
    pub(super) fn hint(&mut self, asked: bool) {
        let (areas, games) = (self.script_areas(), self.script_games());
        let language = self.words.language().to_string();
        let Some(w) = &mut self.writing else { return };
        let map = Map { areas: &areas, names: &[], games: &games };
        let (source, caret) = (w.text.text(), w.text.caret());
        let mut found = hints::hints(source, caret, map, &language);
        let written = &source[found.at.start.min(caret)..caret];
        // (whoever has written it does not need it; and one letter is not enough to know more,
        // unless it stands where only a few can)
        let before = source[..found.at.start.min(caret)].chars().next_back();
        let is_begun = written.chars().count() > 1 || matches!(before, Some('.' | ':' | '"' | '\''));
        if !asked && (!is_begun || found.all.iter().any(|h| h.text == written)) {
            found = Hints::default();
        }
        (w.hints, w.chosen, w.first) = (found, 0, 0);
        self.fresh = true;
    }

    fn close_hints(&mut self) {
        if let Some(w) = &mut self.writing {
            (w.hints, w.chosen, w.first) = (Hints::default(), 0, 0);
        }
        self.fresh = true;
    }

    fn choose_hint(&mut self, by: isize) {
        if let Some(w) = &mut self.writing {
            let n = w.hints.all.len().max(1);
            // (one step goes round, a page does not)
            w.chosen = match by {
                -1 | 1 => (w.chosen + n).saturating_add_signed(by) % n,
                _ => w.chosen.saturating_add_signed(by).min(n - 1),
            };
            w.first = w.first.clamp((w.chosen + 1).saturating_sub(OFFERED), w.chosen);
        }
        self.fresh = true;
    }

    /// Writes the word that is chosen, with the brackets of a function around the caret.
    fn take_hint(&mut self) {
        let Some(w) = &self.writing else { return };
        let Some(h) = w.hints.all.get(w.chosen).cloned() else { return };
        let at = w.hints.at.clone();
        let next = w.text.text()[at.end..].chars().next();
        let (mut text, mut back) = (h.text, 0);
        if let About::Row(r) = h.about
            && r.is_called()
            && !matches!(next, Some('(' | '{' | '"' | '\''))
        {
            let braces = r.takes.starts_with('{') && r.takes.ends_with('}');
            text.push_str(if braces { "{  }" } else { "()" });
            back = if braces { 2 } else { usize::from(!r.takes.is_empty()) };
        }
        self.change_script(|t| {
            t.replace(at, &text);
            t.put(t.caret() - back, false);
        });
        self.close_hints();
    }

    /// Something typed while the text is open.
    pub(crate) fn write_in_script(&mut self, typed: &str) {
        self.change_script(|t| t.insert(typed));
        match typed.chars().next_back() {
            Some(c) if c.is_alphanumeric() || matches!(c, '_' | '.' | ':' | '"' | '\'') => self.hint(false),
            _ => self.close_hints(),
        }
    }

    pub(crate) fn key_in_script(&mut self, key: Key, ch: Option<char>, mods: Mods) {
        let (ctrl, shift) = (mods.has(Mods::CTRL), mods.has(Mods::SHIFT));
        let is_open = self.writing.as_ref().is_some_and(|w| !w.hints.all.is_empty());
        if is_open && !ctrl && !shift {
            match key {
                Key::ArrowUp => return self.choose_hint(-1),
                Key::ArrowDown => return self.choose_hint(1),
                Key::PageUp => return self.choose_hint(-(OFFERED as isize)),
                Key::PageDown => return self.choose_hint(OFFERED as isize),
                Key::Enter | Key::NumpadEnter | Key::Tab => return self.take_hint(),
                Key::Escape => return self.close_hints(),
                _ => {}
            }
        }
        let go = match key {
            Key::ArrowLeft if ctrl => Some(Go::WordLeft),
            Key::ArrowRight if ctrl => Some(Go::WordRight),
            Key::ArrowLeft => Some(Go::Left),
            Key::ArrowRight => Some(Go::Right),
            Key::ArrowUp => Some(Go::Up),
            Key::ArrowDown => Some(Go::Down),
            Key::PageUp => Some(Go::PageUp),
            Key::PageDown => Some(Go::PageDown),
            Key::Home if ctrl => Some(Go::Top),
            Key::End if ctrl => Some(Go::Bottom),
            Key::Home => Some(Go::Home),
            Key::End => Some(Go::End),
            _ => None,
        };
        if let Some(go) = go {
            if let Some(w) = &mut self.writing {
                w.text.go(go, shift);
            }
            return self.close_hints();
        }
        match key {
            Key::Escape => self.close_top(),
            Key::Enter | Key::NumpadEnter => {
                self.change_script(Text::enter);
                self.close_hints();
            }
            Key::Tab => self.change_script(|t| t.tab(shift)),
            Key::Backspace => {
                self.change_script(|t| t.delete(false, ctrl));
                if is_open { self.hint(false) } else { self.close_hints() }
            }
            Key::Delete if shift => self.copy_script(true),
            Key::Delete => self.change_script(|t| t.delete(true, ctrl)),
            Key::Insert if ctrl => self.copy_script(false),
            Key::Insert if shift => self.out.push(Out::Paste),
            Key::Space if ctrl => self.hint(true),
            // (with Alt it types a sign on many keyboards)
            _ if !ctrl || mods.has(Mods::ALT) => {}
            _ => match ch.map(|c| c.to_ascii_lowercase()) {
                Some('a') => {
                    if let Some(w) = &mut self.writing {
                        w.text.choose_all();
                    }
                    self.fresh = true;
                }
                Some('c') => self.copy_script(false),
                Some('x') => self.copy_script(true),
                Some('v') => self.out.push(Out::Paste),
                Some('z') => self.step_script(!shift),
                Some('y') => self.step_script(false),
                Some('s') => self.run(Do::Save),
                Some('f') => self.ui.type_in(0, "search"),
                Some('g') => self.find_in_script(None, !shift),
                // (that key has another place on every keyboard)
                Some('/' | '7' | '-') => self.change_script(Text::remark),
                _ => {}
            },
        }
    }

    pub(crate) fn step_script(&mut self, back: bool) {
        self.change_script(|t| _ = if back { t.undo() } else { t.redo() });
        self.close_hints();
    }

    /// Looks for another text, or for the same one again.
    pub(crate) fn find_in_script(&mut self, what: Option<&str>, forth: bool) {
        if let Some(w) = &mut self.writing {
            if let Some(what) = what {
                w.search = what.into();
                // (the word grows: the one that is found may be the same)
                let start = w.text.marked().start;
                w.text.put(start, false);
            }
            let search = w.search.clone();
            w.text.find(&search, forth);
        }
        self.close_hints();
    }

    pub(crate) fn point_in_script(&mut self, at: (f32, f32), grip: Grip) {
        if matches!(grip, Grip::Over) {
            return;
        }
        let Some((row, cell)) = self.ui.lines_spot(TEXT, at) else { return };
        let now = self.now;
        let popup = match self.ui_popup() {
            Some(p) if grip == Grip::Down => p.at((row, cell)),
            _ => None,
        };
        if let (Some(n), Some(w)) = (popup, &mut self.writing) {
            w.chosen = (w.first + n).min(w.hints.all.len().saturating_sub(1));
            return self.take_hint();
        }
        let Some(w) = &mut self.writing else { return };
        let (top, left) = w.text.seen();
        // (held above the first line it goes on upwards)
        let line = if at.1 <= 0.0 { top.saturating_sub(1) } else { (top + row).min(w.text.len() - 1) };
        let byte = w.text.at(line, left + cell);
        match grip {
            Grip::Down => {
                let again = now - w.pressed.0 < TWICE && w.pressed.1 == byte;
                let times = if again { w.pressed.2 % 3 + 1 } else { 1 };
                w.pressed = (now, byte, times);
                w.marks = times == 1;
                match times {
                    1 => w.text.put(byte, false),
                    2 => w.text.choose_word(),
                    _ => w.text.choose_lines(line, line),
                }
            }
            Grip::Move if w.marks => w.text.put(byte, true),
            Grip::Move | Grip::Over => return,
            Grip::Up | Grip::Cancel => w.marks = false,
        }
        self.close_hints();
    }

    /// The list of words as it was drawn last.
    fn ui_popup(&self) -> Option<Popup> {
        let w = self.writing.as_ref()?;
        if w.hints.all.is_empty() {
            return None;
        }
        self.ui.lines_of(TEXT)?.popup.clone()
    }

    pub(crate) fn roll_script(&mut self, steps: f32) {
        if let Some(w) = &mut self.writing {
            w.text.scroll((steps * 3.0).round() as isize);
        }
        self.fresh = true;
    }

    /// How much room the text has now.
    pub(crate) fn fit_script(&mut self) {
        if !matches!(self.sheets.last(), Some(Sheet::Script(View::Text))) {
            return;
        }
        let room = self.ui.lines_room(TEXT);
        if let (Some(w), Some(room)) = (&mut self.writing, room)
            && w.text.room() != room
            && room.0 > 0
        {
            w.text.set_room(room.0, room.1);
            self.fresh = true;
        }
    }

    // ---- one line in a field ----

    pub(super) fn line_page(&mut self) -> Page {
        let Some(w) = &self.writing else { return Page::default() };
        let n = w.text.spot(w.text.caret()).0;
        let line = w.text.line(n).trim_start().to_string();
        let title = self.words.fill("map-script-line-n", &[("n", &(n + 1).to_string())]);
        let hint = self.words.say("map-type-here");
        let field = self.entry(
            "script-line-text",
            Do::ScriptWrite,
            wusel_ui::page::Value::Text { text: line.into(), hint: hint.into(), most: 400 },
        );
        let acts = vec![
            self.small_item("script-line-before", Sign::Up, Do::ScriptStep(-1)),
            self.small_item("script-line-next", Sign::Down, Do::ScriptStep(1)),
            self.small_item("script-line-new", Sign::Plus, Do::ScriptNewLine),
            self.small_item("script-line-away", Sign::Cross, Do::ScriptNoLine),
        ];
        Page::new("script line", "script", &title)
            .with("main", Body::Options(vec![field].into()))
            .with("act", Body::Items(Items::new("line acts", acts)))
            .back(&self.words.say("map-back"))
    }

    /// Another text for the line of the caret; it stays as far in as it was.
    pub(crate) fn write_line(&mut self, new: &str) {
        self.change_script(|t| {
            let at = t.line_at(t.spot(t.caret()).0);
            let line = &t.text()[at.clone()];
            let start = at.start + line.len() - line.trim_start().len();
            if t.text()[start..at.end] != *new {
                t.replace(start..at.end, new);
            }
        });
    }

    pub(crate) fn step_line(&mut self, by: isize) {
        if let Some(w) = &mut self.writing {
            w.text.go(if by < 0 { Go::Up } else { Go::Down }, false);
        }
        self.fresh = true;
    }

    /// An empty line behind this one.
    pub(crate) fn new_line(&mut self) {
        self.change_script(|t| {
            t.go(Go::End, false);
            t.enter();
        });
    }

    pub(crate) fn no_line(&mut self) {
        self.change_script(|t| {
            let n = t.spot(t.caret()).0;
            t.choose_lines(n, n);
            t.delete(false, false);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(l: &Lines, n: usize) -> Vec<(usize, &str, Shade)> {
        l.rows[n].pieces.iter().map(|p| (p.0, &*p.1, p.2)).collect()
    }

    #[test]
    fn colours_and_marks_of_what_is_seen() {
        let mut t = Text::new("-- 工a\nlocal n = 3\nplayers:say(\"hi\")\n[[a\nb]]");
        t.set_room(10, 40);
        let l = seen(&t, "SAY", &[(2, true)], (10, 40));
        assert_eq!(texts(&l, 0), [(0, "-- 工a", Shade::Remark)]);
        assert_eq!(texts(&l, 1), [(0, "local", Shade::Keyword), (6, "n", Shade::Plain), (8, "=", Shade::Sign), (10, "3", Shade::Number)]);
        assert_eq!(texts(&l, 2)[..3], [(0, "players", Shade::Known), (7, ":", Shade::Sign), (8, "say", Shade::Known)]);
        assert_eq!((texts(&l, 3), texts(&l, 4)), (vec![(0, "[[a", Shade::Text)], vec![(0, "b]]", Shade::Text)]));
        assert_eq!((&l.rows[2].found, &l.rows[1].wrong), (&vec![(8, 11)], &vec![(0, 11, true)]));
        assert_eq!((l.caret, l.all), (Some((0, 0)), 5));
        // what is marked over the end of a line is seen there, too
        t.choose(3..11);
        let l = seen(&t, "", &[], (10, 40));
        assert_eq!((l.rows[0].marked, l.rows[1].marked, l.rows[2].marked), (Some((3, 7)), Some((0, 3)), None));
    }

    #[test]
    fn a_long_line_is_cut() {
        assert_eq!(cut("abcdef", 0, 2, 3), Some((0, "cde".into())));
        assert_eq!(cut("abc", 4, 2, 9), Some((2, "abc".into())));
        assert_eq!(cut("abc", 0, 5, 9), None);
        // (half of a wide letter is not drawn)
        assert_eq!(cut("工工a", 0, 1, 9), Some((1, "工a".into())));
        let word = |t: &str| (Rc::from(t), Rc::from(""), Shade::Plain);
        let list = |caret| popup(vec![word("a"), word("b"), word("c")], Some(0), caret, (10, 40));
        assert_eq!((list((2, 5)).row, list((8, 5)).row, list((8, 39)).cell), (3, 5, 24));
        assert_eq!((list((2, 5)).at((4, 6)), list((2, 5)).at((6, 6)), list((2, 5)).at((4, 3))), (Some(1), None, None));
    }
}
