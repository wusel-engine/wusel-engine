// SPDX-License-Identifier: GPL-3.0-or-later

//! A text of many lines that somebody writes: where the caret is, what is marked, steps back,
//! search, and which lines are seen. It knows no keys and no screen.
//!
//! Places are bytes of the text, always between two letters. For the screen a line has cells of
//! one width: most letters take one, those of Chinese and the like two.

use std::ops::Range;

/// How far a block goes in.
pub const STEP: usize = 2;
/// So many steps back are kept.
const MOST_STEPS: usize = 500;

/// Where the caret goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up,
    Down,
    /// To the first letter of the line, then to its beginning.
    Home,
    End,
    PageUp,
    PageDown,
    Top,
    Bottom,
}

/// One change, so that it can be taken back.
#[derive(Clone, Debug, PartialEq)]
struct Change {
    at: usize,
    out: String,
    into: String,
    /// Caret and mark before it.
    before: (usize, usize),
    /// Typed letter by letter: the next letter belongs to it.
    is_open: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    text: String,
    /// Where each line begins.
    lines: Vec<usize>,
    caret: usize,
    /// The other end of what is marked; at the caret if nothing is.
    mark: usize,
    /// The cell the caret wants to be in while it goes up and down.
    wish: Option<usize>,
    back: Vec<Change>,
    forth: Vec<Change>,
    /// First line and cell that are seen.
    top: usize,
    left: usize,
    /// Lines and cells there is room for.
    room: (usize, usize),
    /// Counts the changes.
    turn: u64,
}

/// How many cells a letter takes.
pub fn cells_of(c: char) -> usize {
    match c {
        '\t' => STEP,
        '\u{1100}'..='\u{115f}' | '\u{2e80}'..='\u{a4cf}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' | '\u{fe30}'..='\u{fe6f}' | '\u{ff00}'..='\u{ff60}' | '\u{ffe0}'..='\u{ffe6}' => 2,
        '\u{300}'..='\u{36f}' | '\u{200b}'..='\u{200f}' | '\u{fe00}'..='\u{fe0f}' => 0,
        _ => 1,
    }
}

fn is_letter(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// What a line begins with.
fn indent_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

impl Sheet {
    pub fn new(text: &str) -> Sheet {
        let mut s = Sheet { text: text.replace("\r\n", "\n").replace('\r', "\n"), room: (20, 80), ..Sheet::default() };
        s.cut();
        s
    }

    /// Finds the lines again.
    fn cut(&mut self) {
        self.lines.clear();
        self.lines.push(0);
        self.lines.extend(self.text.match_indices('\n').map(|(i, _)| i + 1));
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Another number after every change.
    pub fn turn(&self) -> u64 {
        self.turn
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// There is always a line, but there may be nothing in it.
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// The bytes of a line, without its end.
    pub fn line_at(&self, n: usize) -> Range<usize> {
        let n = n.min(self.lines.len() - 1);
        self.lines[n]..self.lines.get(n + 1).map_or(self.text.len(), |next| next - 1)
    }

    pub fn line(&self, n: usize) -> &str {
        &self.text[self.line_at(n)]
    }

    /// The line a byte is in, from 0.
    pub fn line_of(&self, at: usize) -> usize {
        self.lines.partition_point(|&l| l <= at).max(1) - 1
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    /// Line and cell of a byte.
    pub fn spot(&self, at: usize) -> (usize, usize) {
        let n = self.line_of(at);
        let line = self.line_at(n);
        (n, self.text[line.start..at.clamp(line.start, line.end)].chars().map(cells_of).sum())
    }

    /// The byte at a cell; the nearest one if there is none.
    pub fn at(&self, line: usize, cell: usize) -> usize {
        let line = self.line_at(line);
        let mut there = 0;
        for (i, c) in self.text[line.clone()].char_indices() {
            let wide = cells_of(c);
            // (the second half of a letter belongs to the next place)
            if wide > 0 && there + wide.div_ceil(2) > cell {
                return line.start + i;
            }
            there += wide;
        }
        line.end
    }

    /// What is marked.
    pub fn marked(&self) -> Range<usize> {
        self.caret.min(self.mark)..self.caret.max(self.mark)
    }

    pub fn marked_text(&self) -> &str {
        &self.text[self.marked()]
    }

    /// The first line and cell that are seen.
    pub fn seen(&self) -> (usize, usize) {
        (self.top, self.left)
    }

    /// There is room for so many lines and cells.
    pub fn set_room(&mut self, lines: usize, cells: usize) {
        let room = (lines.max(1), cells.max(4));
        if room != self.room {
            self.room = room;
            self.follow();
        }
    }

    /// Moves what is seen, not the caret.
    pub fn scroll(&mut self, lines: isize) {
        // (the last line may go up to the middle)
        let most = self.lines.len().saturating_sub(self.room.0.div_ceil(2));
        self.top = self.top.saturating_add_signed(lines).min(most);
    }

    /// Moves what is seen until the caret is in it.
    fn follow(&mut self) {
        let (line, cell) = self.spot(self.caret);
        let (lines, cells) = self.room;
        self.top = self.top.clamp((line + 1).saturating_sub(lines), line);
        // (a few cells beside it, or nobody sees what stands there)
        let beside = 4.min(cells / 4);
        if cell < self.left + beside {
            self.left = cell.saturating_sub(beside);
        } else if cell + beside >= self.left + cells {
            self.left = cell + beside + 1 - cells;
        }
    }

    fn before(&self, at: usize) -> Option<char> {
        self.text[..at].chars().next_back()
    }

    fn after(&self, at: usize) -> Option<char> {
        self.text[at..].chars().next()
    }

    /// Where a word begins (or ends) from a place on.
    fn word(&self, at: usize, forth: bool) -> usize {
        let step = |at: usize| if forth { self.after(at).map(|c| (c, at + c.len_utf8())) } else { self.before(at).map(|c| (c, at - c.len_utf8())) };
        let (mut at, mut kind) = (at, None);
        while let Some((c, next)) = step(at) {
            let this = if c.is_whitespace() { 0 } else if is_letter(c) { 1 } else { 2 };
            match kind {
                // (what is empty before the word goes along)
                None if this == 0 => {}
                None => kind = Some(this),
                Some(k) if k != this => break,
                Some(_) => {}
            }
            at = next;
        }
        at
    }

    /// Goes there; `marks`: what lies between is marked.
    pub fn go(&mut self, to: Go, marks: bool) {
        let (line, cell) = self.spot(self.caret);
        let last = self.lines.len() - 1;
        let marked = self.marked();
        let has_wish = matches!(to, Go::Up | Go::Down | Go::PageUp | Go::PageDown);
        let wish = self.wish.filter(|_| has_wish).unwrap_or(cell);
        let page = self.room.0.saturating_sub(2).max(1);
        let at = match to {
            // (from a mark the arrows go to its ends)
            Go::Left if !marks && !marked.is_empty() => marked.start,
            Go::Right if !marks && !marked.is_empty() => marked.end,
            Go::Left => self.caret - self.before(self.caret).map_or(0, char::len_utf8),
            Go::Right => self.caret + self.after(self.caret).map_or(0, char::len_utf8),
            Go::WordLeft => self.word(self.caret, false),
            Go::WordRight => self.word(self.caret, true),
            Go::Up if line == 0 => 0,
            Go::Down if line == last => self.text.len(),
            Go::Up => self.at(line - 1, wish),
            Go::Down => self.at(line + 1, wish),
            Go::PageUp => self.at(line.saturating_sub(page), wish),
            Go::PageDown => self.at((line + page).min(last), wish),
            Go::Home => {
                let begin = self.line_at(line).start;
                let first = begin + indent_of(self.line(line)).len();
                if self.caret == first { begin } else { first }
            }
            Go::End => self.line_at(line).end,
            Go::Top => 0,
            Go::Bottom => self.text.len(),
        };
        self.put(at, marks);
        self.wish = has_wish.then_some(wish);
    }

    /// The caret to a byte.
    pub fn put(&mut self, at: usize, marks: bool) {
        let mut at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        self.caret = at;
        if !marks {
            self.mark = at;
        }
        self.wish = None;
        // (what is typed next is a step of its own)
        if let Some(c) = self.back.last_mut() {
            c.is_open = false;
        }
        self.follow();
    }

    /// Marks these bytes, with the caret at their end.
    pub fn choose(&mut self, at: Range<usize>) {
        self.put(at.start, false);
        self.put(at.end, true);
    }

    pub fn choose_all(&mut self) {
        let seen = (self.top, self.left);
        self.choose(0..self.text.len());
        // (nobody wants to be somewhere else afterwards)
        (self.top, self.left) = seen;
    }

    /// Marks the word at the caret.
    pub fn choose_word(&mut self) {
        let line = self.line_at(self.line_of(self.caret));
        let text = &self.text[line.clone()];
        let at = self.caret - line.start;
        let from = text[..at].char_indices().rev().take_while(|(_, c)| is_letter(*c)).last().map_or(at, |(i, _)| i);
        let to = text[at..].char_indices().find(|(_, c)| !is_letter(*c)).map_or(text.len(), |(i, _)| at + i);
        self.choose(line.start + from..line.start + to);
    }

    /// Marks whole lines, with the end of the last one.
    pub fn choose_lines(&mut self, from: usize, to: usize) {
        let (from, to) = (from.min(to), from.max(to));
        let end = self.lines.get(to + 1).copied().unwrap_or(self.text.len());
        self.choose(self.line_at(from).start..end);
    }

    /// Puts something in the place of these bytes. All changes come through here.
    fn change(&mut self, at: Range<usize>, into: &str, is_open: bool) {
        let before = (self.caret, self.mark);
        let out = self.text[at.clone()].to_string();
        self.text.replace_range(at.clone(), into);
        self.cut();
        self.turn += 1;
        self.forth.clear();
        let end = at.start + into.len();
        (self.caret, self.mark, self.wish) = (end, end, None);
        match self.back.last_mut() {
            // (what is typed in one go is one step, line by line)
            Some(last) if is_open && last.is_open && out.is_empty() && last.at + last.into.len() == at.start => last.into.push_str(into),
            _ => self.back.push(Change { at: at.start, out, into: into.into(), before, is_open }),
        }
        if self.back.len() > MOST_STEPS {
            self.back.remove(0);
        }
        self.follow();
    }

    /// Puts something in the place of these bytes, as one step.
    pub fn replace(&mut self, at: Range<usize>, into: &str) {
        self.change(at, into, false);
    }

    /// Another text instead of the whole one: only what differs is changed, so that the caret
    /// stays with what it stands at.
    pub fn become_text(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n");
        if text == self.text {
            return;
        }
        let same = |a: &mut dyn Iterator<Item = char>, b: &mut dyn Iterator<Item = char>| a.zip(b).take_while(|(a, b)| a == b).map(|(c, _)| c.len_utf8()).sum::<usize>();
        let head = same(&mut self.text.chars(), &mut text.chars());
        let tail = same(&mut self.text[head..].chars().rev(), &mut text[head..].chars().rev());
        self.change(head..self.text.len() - tail, &text[head..text.len() - tail], false);
    }

    /// What is typed takes the place of what is marked.
    pub fn insert(&mut self, text: &str) {
        let text: String = text.replace("\r\n", "\n").chars().filter(|c| *c == '\n' || *c == '\t' || !c.is_control()).collect();
        if text.is_empty() && self.marked().is_empty() {
            return;
        }
        let one = text.chars().count() == 1 && !text.contains('\n') && self.marked().is_empty();
        self.change(self.marked(), &text, one);
        // the word that ends a block goes back out with its last letter
        if one {
            self.go_out();
        }
    }

    /// A line of only `end`, `else`, `until` or a closing bracket, just written, stands as far in as
    /// the line that opened the block.
    fn go_out(&mut self) {
        let n = self.line_of(self.caret);
        let line = self.line(n);
        let word = line.trim();
        let is_end = matches!(word, "end" | "else" | "elseif" | "until" | "}" | ")") && self.caret == self.line_at(n).end;
        let indent = indent_of(line);
        if !is_end || n == 0 {
            return;
        }
        let mut above = (0..n).rev().map(|n| self.line(n)).filter(|l| !l.trim().is_empty());
        let Some(wanted) = above.next().map(|l| if opens(l) { indent_of(l).len() } else { indent_of(l).len().saturating_sub(STEP) }) else { return };
        if indent.len() > wanted {
            let start = self.line_at(n).start;
            let caret = self.caret - (indent.len() - wanted);
            self.change(start + wanted..start + indent.len(), "", false);
            (self.caret, self.mark) = (caret, caret);
            self.join();
        }
    }

    /// The last two changes are one step.
    fn join(&mut self) {
        if let [.., first, last] = &mut self.back[..]
            && last.out.chars().all(|c| c == ' ' || c == '\t')
            && last.into.is_empty()
            && last.at + last.out.len() <= first.at + first.into.len()
            && last.at >= first.at
        {
            let at = last.at - first.at;
            first.into.replace_range(at..at + last.out.len(), "");
            first.is_open = false;
            self.back.pop();
        }
    }

    /// A new line, as far in as this one, or one step further behind something that opens a block.
    pub fn enter(&mut self) {
        let at = self.marked();
        let line = self.line_at(self.line_of(at.start));
        let head = &self.text[line.start..at.start];
        let mut indent = indent_of(head).to_string();
        if opens(head) {
            indent.push_str(&" ".repeat(STEP));
        }
        self.change(at, &format!("\n{indent}"), false);
    }

    /// Takes away what is marked, or the letter before the caret (behind it). `word`: a whole word.
    pub fn delete(&mut self, forth: bool, word: bool) {
        let mut at = self.marked();
        if at.is_empty() {
            let c = self.caret;
            let head = &self.text[self.line_at(self.line_of(c)).start..c];
            let to = match (forth, word) {
                (true, true) => self.word(c, true),
                (false, true) => self.word(c, false),
                (true, false) => c + self.after(c).map_or(0, char::len_utf8),
                // (from the first letter of a line, one step out)
                (false, false) if !head.is_empty() && head.bytes().all(|b| b == b' ') => c - (head.len() - 1) % STEP - 1,
                (false, false) => c - self.before(c).map_or(0, char::len_utf8),
            };
            at = c.min(to)..c.max(to);
        }
        if !at.is_empty() {
            self.change(at, "", false);
        }
    }

    /// The lines that are marked, from the first to the last. (One of which nothing is marked but
    /// its beginning does not belong to them.)
    fn chosen_lines(&self) -> (usize, usize) {
        let at = self.marked();
        let (from, to) = (self.line_of(at.start), self.line_of(at.end));
        (from, if to > from && at.end == self.line_at(to).start { to - 1 } else { to })
    }

    /// Changes whole lines and marks them afterwards.
    fn each_line(&mut self, f: impl Fn(&str) -> String) {
        let (from, to) = self.chosen_lines();
        let at = self.line_at(from).start..self.line_at(to).end;
        let new: Vec<String> = (from..=to).map(|n| f(self.line(n))).collect();
        let new = new.join("\n");
        if self.text[at.clone()] == new {
            return;
        }
        let was_one = from == to && self.marked().is_empty();
        let (caret, old) = (self.caret, at.len());
        self.change(at.clone(), &new, false);
        if was_one {
            let caret = (caret + new.len()).saturating_sub(old).clamp(at.start, at.start + new.len());
            self.put(caret, false);
        } else {
            self.choose(at.start..at.start + new.len());
        }
    }

    /// Tab: marked lines go in or out, else spaces come up to the next step.
    pub fn tab(&mut self, out: bool) {
        let (from, to) = self.chosen_lines();
        if out {
            self.each_line(|l| {
                let less = indent_of(l).len().min(STEP);
                l[less..].to_string()
            });
        } else if from != to {
            self.each_line(|l| if l.is_empty() { String::new() } else { format!("{}{l}", " ".repeat(STEP)) });
        } else {
            let (_, cell) = self.spot(self.marked().start);
            self.change(self.marked(), &" ".repeat(STEP - cell % STEP), false);
        }
    }

    /// Makes remarks of the lines, or lines of the remarks.
    pub fn remark(&mut self) {
        let (from, to) = self.chosen_lines();
        let is_all = (from..=to).map(|n| self.line(n).trim_start()).filter(|l| !l.is_empty()).all(|l| l.starts_with("--"));
        self.each_line(|l| {
            let (indent, rest) = l.split_at(indent_of(l).len());
            match rest.strip_prefix("--") {
                _ if rest.is_empty() => l.to_string(),
                Some(rest) if is_all => format!("{indent}{}", rest.strip_prefix(' ').unwrap_or(rest)),
                _ => format!("{indent}-- {rest}"),
            }
        });
    }

    /// Takes the last step back. `false`: there is none.
    pub fn undo(&mut self) -> bool {
        let Some(c) = self.back.pop() else { return false };
        self.text.replace_range(c.at..c.at + c.into.len(), &c.out);
        self.cut();
        self.turn += 1;
        (self.caret, self.mark, self.wish) = (c.before.0, c.before.1, None);
        self.forth.push(c);
        self.follow();
        true
    }

    /// Does again what was taken back.
    pub fn redo(&mut self) -> bool {
        let Some(mut c) = self.forth.pop() else { return false };
        self.text.replace_range(c.at..c.at + c.out.len(), &c.into);
        self.cut();
        self.turn += 1;
        let end = c.at + c.into.len();
        (self.caret, self.mark, self.wish) = (end, end, None);
        c.is_open = false;
        self.back.push(c);
        self.follow();
        true
    }

    /// Where something stands, big and small letters alike.
    pub fn finds(&self, what: &str) -> Vec<Range<usize>> {
        if what.is_empty() {
            return Vec::new();
        }
        let same = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
        let mut all: Vec<Range<usize>> = Vec::new();
        for (i, _) in self.text.char_indices() {
            if all.last().is_some_and(|r| i < r.end) {
                continue;
            }
            let mut rest = self.text[i..].chars();
            if what.chars().all(|w| rest.next().is_some_and(|c| same(c, w))) {
                all.push(i..self.text.len() - rest.as_str().len());
            }
        }
        all
    }

    /// Marks the next place where something stands, round the end. `false`: it is nowhere.
    pub fn find(&mut self, what: &str, forth: bool) -> bool {
        let all = self.finds(what);
        let here = self.marked();
        let next = if forth {
            all.iter().find(|r| r.start >= here.end.max(here.start + usize::from(!here.is_empty()))).or(all.first())
        } else {
            all.iter().rev().find(|r| r.end <= here.start).or(all.last())
        };
        let Some(r) = next.cloned() else { return false };
        self.choose(r);
        // (in the middle, so that one sees what is around it)
        let line = self.line_of(self.caret);
        if line < self.top + 2 || line + 3 > self.top + self.room.0 {
            self.top = line.saturating_sub(self.room.0 / 2);
        }
        true
    }

    /// Goes to a line, counted from 1, and shows it in the middle.
    pub fn show_line(&mut self, n: usize) {
        let n = n.clamp(1, self.lines.len()) - 1;
        self.put(self.line_at(n).start + indent_of(self.line(n)).len(), false);
        self.top = n.saturating_sub(self.room.0 / 2);
    }
}

/// Whether what follows this line stands further in.
fn opens(line: &str) -> bool {
    let line = line.split("--").next().unwrap_or("").trim_end();
    let last = line.rsplit(|c: char| !is_letter(c)).next().unwrap_or("");
    if line.ends_with(['{', '(', '[']) || matches!(last, "then" | "do" | "repeat" | "else") {
        return true;
    }
    // (a function whose names have just been closed)
    line.ends_with(')') && line.rfind("function").is_some_and(|i| {
        let rest = &line[i + 8..];
        rest.matches('(').count() == rest.matches(')').count() && rest.find(')') == Some(rest.len() - 1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet with the caret at `|`, or what is between two of them marked.
    fn sheet(text: &str) -> Sheet {
        let mut s = Sheet::new(&text.replace('|', ""));
        let at: Vec<usize> = text.match_indices('|').enumerate().map(|(n, (i, _))| i - n).collect();
        s.choose(at[0]..*at.last().unwrap());
        s
    }

    fn shown(s: &Sheet) -> String {
        let (mut text, at) = (s.text().to_string(), s.marked());
        text.insert(at.end, '|');
        if !at.is_empty() {
            text.insert(at.start, '|');
        }
        text
    }

    fn typed(s: &mut Sheet, text: &str) {
        text.chars().for_each(|c| if c == '\n' { s.enter() } else { s.insert(&c.to_string()) });
    }

    #[test]
    fn letters_and_lines() {
        let mut s = sheet("wait(|)\nü工b");
        assert_eq!((s.len(), s.line(1), s.spot(s.caret())), (2, "ü工b", (0, 5)));
        s.insert("5");
        assert_eq!(shown(&s), "wait(5|)\nü工b");
        // the caret keeps its column over a shorter line, and wide letters count twice
        s.go(Go::Down, false);
        assert_eq!(shown(&s), "wait(5)\nü工b|");
        s.go(Go::Up, false);
        assert_eq!(shown(&s), "wait(5|)\nü工b");
        assert_eq!((s.at(1, 1), s.at(1, 2), s.at(1, 3), s.at(1, 99)), (10, 13, 13, 14));
        s.delete(false, false);
        s.delete(false, true);
        assert_eq!(shown(&s), "wait|)\nü工b");
        s.delete(true, false);
        s.go(Go::End, false);
        s.delete(true, false);
        assert_eq!(shown(&s), "wait|ü工b");
        for (n, text) in ["wait|\nü工b", "wait|)\nü工b", "wait(|)\nü工b", "wait(5|)\nü工b", "wait(|)\nü工b"].into_iter().enumerate() {
            assert!(s.undo());
            assert_eq!(shown(&s), text, "{n}");
        }
        assert!(!s.undo());
        while s.redo() {}
        assert_eq!(s.text(), "waitü工b");
    }

    #[test]
    fn blocks_go_in_and_out() {
        let mut s = sheet("|");
        typed(&mut s, "on(\"attacked\", function(e)\nif e.by then\nprint(1)\nelse\nprint(2)\nend\nend");
        assert_eq!(s.text(), "on(\"attacked\", function(e)\n  if e.by then\n    print(1)\n  else\n    print(2)\n  end\nend");
        // what goes out by itself is no step of its own
        assert!(s.undo());
        assert_eq!(s.text(), "on(\"attacked\", function(e)\n  if e.by then\n    print(1)\n  else\n    print(2)\n  end\n  ");
        let mut s = sheet("a {|\n");
        typed(&mut s, "\nb = 1,\n}");
        assert_eq!(s.text(), "a {\n  b = 1,\n}\n");
        for (line, is) in [("f(function() ", true), ("f(function() end)", false), ("x = f(a, function(a, b)", true), ("if a then return end", false), ("a = { -- x", true), ("-- then", false)] {
            assert_eq!(opens(line), is, "{line}");
        }
    }

    #[test]
    fn lines_together() {
        let mut s = sheet("a\n|b\n\nc\n|d");
        s.tab(false);
        assert_eq!(shown(&s), "a\n|  b\n\n  c|\nd");
        s.remark();
        assert_eq!(shown(&s), "a\n|  -- b\n\n  -- c|\nd");
        s.remark();
        s.tab(true);
        assert_eq!(shown(&s), "a\n|b\n\nc|\nd");
        let mut s = sheet("ab|c");
        s.tab(true);
        assert_eq!(shown(&s), "ab|c");
        s.tab(false);
        assert_eq!(shown(&s), "ab  |c");
        s.remark();
        assert_eq!(shown(&s), "-- ab  |c");
        let mut s = sheet("    |x");
        s.delete(false, false);
        assert_eq!(shown(&s), "  |x");
    }

    #[test]
    fn words_and_marks() {
        let mut s = sheet("local me_2 = player(|1)");
        s.go(Go::WordLeft, false);
        s.go(Go::WordLeft, true);
        assert_eq!(shown(&s), "local me_2 = |player|(1)");
        s.go(Go::WordLeft, false);
        s.go(Go::WordLeft, false);
        s.choose_word();
        assert_eq!(s.marked_text(), "me_2");
        s.insert("you");
        assert_eq!(shown(&s), "local you| = player(1)");
        s.go(Go::Home, true);
        assert_eq!(s.marked_text(), "local you");
        s.go(Go::Left, false);
        assert_eq!(s.marked(), 0..0);
        s.go(Go::Bottom, false);
        assert_eq!(s.caret(), s.text().len());
        s.choose_lines(0, 0);
        s.insert("");
        assert!(s.is_empty());
    }

    #[test]
    fn search_goes_round() {
        let mut s = sheet("|Wait(1)\nwait(2)\nprint(\"WAIT\")");
        assert_eq!(s.finds("wait").len(), 3);
        for at in [0, 8, 23, 0] {
            assert!(s.find("wait", true));
            assert_eq!(s.marked().start, at);
        }
        assert!(s.find("wait", false) && s.marked().start == 23);
        assert!(!s.find("nothing", true) && !s.find("", true));
    }

    #[test]
    fn what_is_seen_follows() {
        let text: String = (0..100).map(|n| format!("line {n}\n")).collect();
        let mut s = Sheet::new(&text);
        s.set_room(10, 20);
        s.go(Go::PageDown, false);
        s.go(Go::PageDown, false);
        assert_eq!((s.spot(s.caret()).0, s.seen().0), (16, 7));
        s.scroll(1000);
        assert_eq!(s.seen().0, 96);
        s.go(Go::Down, false);
        assert_eq!(s.seen().0, 17);
        s.show_line(50);
        assert_eq!((s.line_of(s.caret()), s.seen().0), (49, 44));
        s.go(Go::Top, false);
        s.insert(&"x".repeat(50));
        assert_eq!(s.seen(), (0, 35));
        s.go(Go::Home, false);
        assert_eq!(s.seen(), (0, 0));
    }

    #[test]
    fn another_text_keeps_the_rest() {
        let mut s = sheet("a\nbb\ncccc|c");
        s.become_text("a\nbXb\nccccc");
        assert_eq!(s.text(), "a\nbXb\nccccc");
        assert!(s.undo());
        assert_eq!(shown(&s), "a\nbb\ncccc|c");
        s.become_text("");
        assert!(s.is_empty() && s.undo());
        assert_eq!(s.text(), "a\nbb\nccccc");
    }
}
