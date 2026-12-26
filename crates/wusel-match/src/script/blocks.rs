// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules of a script (`rule{ when = …, does = … }`) as blocks one can show and change, one
//! after the other. A change touches only the words it is about: whatever else stands in the
//! script, remarks too, stays as its author wrote it. All other code is no block.

use super::api::{self, Gives, Of};
use super::check::parts;
use super::words;
use std::fmt::Write;
use std::ops::Range;
use wusel_lua::{Word, placed};

mod worded;

pub use worded::{Worded, in_languages};

/// Something in a block: what it is, and where it stands in the script.
#[derive(Clone, Debug, PartialEq)]
pub struct Term {
    pub at: Range<usize>,
    pub is: Is,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Is {
    Text(String),
    /// `text{ en = "Hello", de = "Hallo" }`, by language.
    Worded(Vec<(String, String)>),
    Number(f64),
    /// `{ "soldiers", me, "<", 10 }`.
    Sentence(Sentence),
    /// Whatever else Lua can say: `me`, `player(1)`, `function(e) … end`.
    Code,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sentence {
    pub at: Range<usize>,
    /// The first word; empty for a function that stands there instead.
    pub name: String,
    pub parts: Vec<Term>,
    /// The braces, as a number of the words.
    braces: usize,
}

/// `when` or `does`.
#[derive(Clone, Debug, PartialEq)]
pub struct List {
    pub at: Range<usize>,
    pub all: Vec<Sentence>,
    /// `None`: it is one sentence without braces around it.
    braces: Option<usize>,
}

/// `on`: the event, and what it must have.
#[derive(Clone, Debug, PartialEq)]
pub struct On {
    pub at: Range<usize>,
    pub event: Term,
    pub which: Vec<(String, Term)>,
}

impl On {
    /// The name of the event, if it is written there.
    pub fn event_name(&self) -> &str {
        if let Is::Text(name) = &self.event.is { name } else { "" }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// All of it, from `rule` to the last brace.
    pub at: Range<usize>,
    pub line: u32,
    pub name: Option<Term>,
    pub on: Option<On>,
    pub when: Option<List>,
    pub does: Option<List>,
    pub pause: Option<Term>,
    pub times: Option<Term>,
    braces: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    When,
    Does,
}

impl Side {
    fn key(self) -> &'static str {
        match self {
            Side::When => "when",
            Side::Does => "does",
        }
    }
}

/// A script with its blocks. Every change answers the new text, which is read again.
pub struct Blocks<'a> {
    source: &'a str,
    all: Vec<(Word, Range<usize>)>,
    pub blocks: Vec<Block>,
}

/// A text as Lua writes it.
pub fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\n' => out += "\\n",
            '\r' => {}
            c => out.push(c),
        }
    }
    out + "\""
}

/// The script with a new block at its end.
pub fn with_new(source: &str, block: &str) -> String {
    let before = source.trim_end();
    let gap = if before.is_empty() { "" } else { "\n\n" };
    format!("{before}{gap}{block}\n")
}

impl<'a> Blocks<'a> {
    /// Why it cannot be read comes with its line.
    pub fn read(source: &'a str) -> Result<Blocks<'a>, (String, u32)> {
        let mut b = Blocks { source, all: placed(source)?, blocks: Vec::new() };
        for i in 0..b.all.len() {
            let is_other = i > 0 && [".", ":", "function"].iter().any(|s| b.is(i - 1, s));
            let braces = if b.is(i + 1, "(") { i + 2 } else { i + 1 };
            if !is_other && b.all[i].0.name() == Some("rule") && b.is(braces, "{") {
                b.blocks.extend(b.block(i, braces));
            }
        }
        Ok(b)
    }

    fn is(&self, i: usize, sign: &str) -> bool {
        self.all.get(i).is_some_and(|w| w.0.is(sign))
    }

    /// What stands in the braces at `i`, and where they end.
    fn parts(&self, i: usize) -> (Vec<Range<usize>>, usize) {
        parts(|n, sign| self.is(n, sign), self.all.len(), i)
    }

    /// Where some words stand in the text.
    fn place(&self, words: &Range<usize>) -> Range<usize> {
        self.all[words.start].1.start..self.all[words.end - 1].1.end
    }

    /// The values with a name among the parts.
    fn named(&self, parts: &[Range<usize>]) -> Vec<(String, Range<usize>)> {
        let with_name = parts.iter().filter(|p| p.len() > 2 && self.is(p.start + 1, "="));
        with_name.filter_map(|p| Some((self.all[p.start].0.name()?.to_owned(), p.start + 2..p.end))).collect()
    }

    fn block(&self, i: usize, braces: usize) -> Option<Block> {
        let (parts, end) = self.parts(braces);
        let end = if braces > i + 1 && self.is(end + 1, ")") { end + 1 } else { end };
        let named = self.named(&parts);
        let of = |key: &str| named.iter().find(|n| n.0 == key).map(|n| n.1.clone());
        let at = self.place(&(i..(end + 1).min(self.all.len())));
        Some(Block {
            line: 1 + self.source[..at.start].matches('\n').count() as u32,
            at,
            name: of("name").map(|v| self.term(v)),
            on: of("on").and_then(|v| self.event(v)),
            when: of("when").map(|v| self.list(v)),
            does: of("does").map(|v| self.list(v)),
            pause: of("pause").map(|v| self.term(v)),
            times: of("times").map(|v| self.term(v)),
            braces,
        })
    }

    fn term(&self, v: Range<usize>) -> Term {
        let is = match &self.all[v.clone()] {
            [(Word::Text(t), _)] => Is::Text(t.clone()),
            [(Word::Number(n), _)] => Is::Number(*n),
            [(Word::Sign("-"), _), (Word::Number(n), _)] => Is::Number(-n),
            _ => match self.worded_term(&v) {
                Some(all) => Is::Worded(all),
                None => self.sentence(&v).filter(|s| !s.name.is_empty()).map_or(Is::Code, Is::Sentence),
            },
        };
        Term { at: self.place(&v), is }
    }

    /// `None`: something that cannot be one.
    fn sentence(&self, v: &Range<usize>) -> Option<Sentence> {
        let at = self.place(v);
        if !self.is(v.start, "{") {
            return Some(Sentence { at, name: String::new(), parts: Vec::new(), braces: v.start });
        }
        let (parts, end) = self.parts(v.start);
        let (first, rest) = parts.split_first()?;
        let Word::Text(name) = &self.all[first.start].0 else { return None };
        let fits = end + 1 == v.end && first.len() == 1;
        fits.then(|| Sentence { at, name: name.clone(), parts: rest.iter().map(|p| self.term(p.clone())).collect(), braces: v.start })
    }

    fn list(&self, v: Range<usize>) -> List {
        let at = self.place(&v);
        let is_one = !self.is(v.start, "{") || matches!(self.all.get(v.start + 1), Some((Word::Text(_), _)));
        if is_one {
            return List { at, all: self.sentence(&v).into_iter().collect(), braces: None };
        }
        let other = |p: &Range<usize>| Sentence { at: self.place(p), name: String::new(), parts: Vec::new(), braces: p.start };
        let all = self.parts(v.start).0.iter().map(|p| self.sentence(p).unwrap_or_else(|| other(p))).collect();
        List { at, all, braces: Some(v.start) }
    }

    fn event(&self, v: Range<usize>) -> Option<On> {
        let at = self.place(&v);
        if !self.is(v.start, "{") {
            return Some(On { at, event: self.term(v), which: Vec::new() });
        }
        let (parts, _) = self.parts(v.start);
        let which = self.named(&parts).into_iter().map(|(key, v)| (key, self.term(v))).collect();
        Some(On { at, event: self.term(parts.first()?.clone()), which })
    }

    // -------------------------------------------------------------- changes

    /// Other words at a place, such as [`Term::at`].
    pub fn with(&self, at: &Range<usize>, words: &str) -> String {
        format!("{}{words}{}", &self.source[..at.start], &self.source[at.end..])
    }

    /// `name`, `on`, `pause` or `times` of a block, as Lua writes it; `None` takes it out.
    pub fn with_part(&self, block: &Block, key: &str, words: Option<&str>) -> String {
        let (parts, _) = self.parts(block.braces);
        let there = parts.iter().position(|p| self.is(p.start + 1, "=") && self.all[p.start].0.name() == Some(key));
        match (there, words) {
            (Some(n), Some(words)) => self.with(&self.place(&(parts[n].start + 2..parts[n].end)), words),
            (Some(n), None) => self.without(block.braces, n),
            (None, Some(words)) => self.with_more(block.braces, &format!("{key} = {words}")),
            (None, None) => self.source.to_owned(),
        }
    }

    /// One more sentence at the end of a side.
    pub fn with_sentence(&self, block: &Block, side: Side, sentence: &str) -> String {
        let list = if side == Side::When { &block.when } else { &block.does };
        match list {
            None => self.with_part(block, side.key(), Some(&format!("{{ {sentence} }}"))),
            Some(List { braces: Some(braces), .. }) => self.with_more(*braces, sentence),
            Some(l) => self.with(&l.at, &format!("{{ {}, {sentence} }}", &self.source[l.at.clone()])),
        }
    }

    /// Without a sentence, by its number.
    pub fn without_sentence(&self, block: &Block, side: Side, n: usize) -> String {
        let list = if side == Side::When { &block.when } else { &block.does };
        match list {
            Some(l) if n < l.all.len() => match l.braces {
                Some(braces) => self.without(braces, n),
                None => self.with(&l.at, "{}"),
            },
            _ => self.source.to_owned(),
        }
    }

    /// Without the block, and without the empty line it leaves.
    pub fn without_block(&self, block: &Block) -> String {
        let (before, after) = (&self.source[..block.at.start], &self.source[block.at.end..]);
        let is_alone = before.trim_end_matches([' ', '\t']).ends_with('\n') || before.trim().is_empty();
        match after.trim_start_matches([' ', '\t', '\r']).strip_prefix('\n') {
            Some(after) if is_alone => {
                let before = before.trim_end_matches([' ', '\t']);
                let after = if before.is_empty() || before.ends_with("\n\n") { after.trim_start_matches('\n') } else { after };
                format!("{before}{after}")
            }
            _ => format!("{before}{after}"),
        }
    }

    /// One more part before the brace that closes those at `braces`.
    fn with_more(&self, braces: usize, words: &str) -> String {
        let (parts, end) = self.parts(braces);
        let Some(last) = parts.last() else {
            let inside = self.all[braces].1.end..self.all.get(end).map_or(self.source.len(), |w| w.1.start);
            return self.with(&inside, &format!(" {words} "));
        };
        let (first, last) = (self.all[parts[0].start].1.start, self.place(last).end);
        let begins = self.source[..first].rfind('\n').map_or(0, |n| n + 1);
        let before = &self.source[begins..first];
        if self.all[braces].1.end > begins || !before.trim().is_empty() {
            // (all in one line, or it begins beside the brace)
            return self.with(&(last..last), &format!(", {words}"));
        }
        // a line of its own, behind the remark that belongs to the last one
        let line = self.source[last..].find('\n').map_or(self.source.len(), |n| last + n);
        let close = self.all.get(end).map_or(self.source.len(), |w| w.1.start);
        let comma = self.all.get(end - 1).filter(|w| w.0.is(",") || w.0.is(";")).map(|w| w.1.end);
        let line = line.min(self.source[..close].trim_end().len().max(last));
        let rest = self.source[last..line].trim_end();
        let sign = if comma.is_some() { "" } else { "," };
        let tail = if comma.is_some() { "," } else { "" };
        format!("{}{sign}{rest}\n{before}{words}{tail}{}", &self.source[..last], &self.source[line..])
    }

    /// Without one of the parts of the braces.
    fn without(&self, braces: usize, n: usize) -> String {
        let (parts, _) = self.parts(braces);
        let mut at = self.place(&parts[n]);
        // the comma behind it goes as well, or else the one before it
        let behind = Some(parts[n].end).filter(|&i| self.is(i, ",") || self.is(i, ";"));
        if let Some(i) = behind {
            at.end = self.all[i].1.end;
        }
        let begins = self.source[..at.start].rfind('\n').map_or(0, |n| n + 1);
        let ends = self.source[at.end..].find('\n').map_or(self.source.len(), |n| at.end + n + 1);
        let after = self.source[at.end..ends].trim();
        if self.source[begins..at.start].trim().is_empty() && (after.is_empty() || after.starts_with("--")) {
            // (it had lines of its own)
            return self.with(&(begins..ends), "");
        }
        if behind.is_some() && after.is_empty() {
            at.start = self.source[..at.start].trim_end_matches([' ', '\t']).len();
        } else if behind.is_some() {
            let gap = self.source[at.end..].len() - self.source[at.end..].trim_start_matches([' ', '\t']).len();
            at.end += gap;
        } else if n > 0 {
            at.start = self.place(&parts[n - 1]).end;
        }
        self.with(&at, "")
    }

    // -------------------------------------------------------------- as code

    /// The same in ordinary lines, for an author who wants to go on by hand. There is no way back.
    pub fn as_code(&self, block: &Block) -> String {
        let begins = self.source[..block.at.start].rfind('\n').map_or(0, |n| n + 1);
        let indent: String = self.source[begins..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        let text = |t: &Option<Term>| t.as_ref().map(|t| self.source[t.at.clone()].to_owned());
        let (pause, times) = (text(&block.pause), text(&block.times));
        let pause = pause.or_else(|| block.on.is_none().then(|| "1".into()));
        let mut own: Vec<(&str, &str, String)> = Vec::new();
        if let Some(p) = &pause {
            own.push(("rests", "0", format!("match.time + {p} * minute")));
        }
        if let Some(t) = &times {
            own.push(("left", t, "left - 1".into()));
        }
        let join = |f: &dyn Fn(&(&str, &str, String)) -> String| own.iter().map(f).collect::<Vec<_>>().join(", ");
        let mut lines: Vec<(usize, String)> = Vec::new();
        if let Some(Is::Text(name)) = block.name.as_ref().map(|t| &t.is) {
            lines.extend(name.lines().map(|l| (0, format!("-- {l}"))));
        }
        lines.push((0, "do".into()));
        if !own.is_empty() {
            lines.push((1, format!("local {} = {}", join(&|o| o.0.into()), join(&|o| o.1.into()))));
        }
        lines.push((1, match &block.on {
            Some(on) => {
                let which = on.which.iter().map(|(key, v)| format!("{key} = {}", &self.source[v.at.clone()])).collect::<Vec<_>>().join(", ");
                let which = if which.is_empty() { String::new() } else { format!("{{ {which} }}, ") };
                format!("on({}, {which}function(e)", &self.source[on.event.at.clone()])
            }
            None => "every(1, function()".into(),
        }));
        let stop = |all: &[&str]| format!("if {} then return end", all.join(" or "));
        let not_yet: Vec<&str> = [pause.as_ref().map(|_| "match.time < rests"), times.as_ref().map(|_| "left < 1")].into_iter().flatten().collect();
        if !not_yet.is_empty() {
            lines.push((2, stop(&not_yet)));
        }
        let when = block.when.iter().flat_map(|l| &l.all);
        let (dice, asks): (Vec<&Sentence>, Vec<&Sentence>) = when.partition(|s| s.name == "chance");
        // (what a function gets that stands there)
        let given = if block.on.is_some() { "(e)" } else { "()" };
        lines.extend(asks.iter().map(|s| (2, format!("if not ({}) then return end", self.asked(s, given)))));
        if !own.is_empty() {
            lines.push((2, format!("{} = {}", join(&|o| o.0.into()), join(&|o| o.2.clone()))));
        }
        lines.extend(dice.iter().map(|s| (2, format!("if not ({}) then return end", self.asked(s, given)))));
        for s in block.does.iter().flat_map(|l| &l.all) {
            if s.name.is_empty() {
                // (a line that begins with a bracket would belong to the one before it)
                lines.push((2, format!("local own = {}", &self.source[s.at.clone()])));
                lines.push((2, format!("own{given}")));
            } else {
                lines.push((2, self.done(s)));
            }
        }
        lines.push((1, "end)".into()));
        lines.push((0, "end".into()));
        let mut code = String::new();
        for (n, (deep, line)) in lines.iter().enumerate() {
            let gap = if n == 0 { String::new() } else { format!("\n{indent}{}", "  ".repeat(*deep)) };
            let _ = write!(code, "{gap}{line}");
        }
        self.with(&block.at, &code)
    }

    /// Who it is about: a text is a part of the event.
    fn who(&self, t: &Term) -> String {
        match &t.is {
            Is::Text(part) => format!("e.{part}"),
            _ => self.source[t.at.clone()].to_owned(),
        }
    }

    fn rest(&self, parts: &[Term]) -> String {
        parts.iter().map(|t| &self.source[t.at.clone()]).collect::<Vec<_>>().join(", ")
    }

    fn asked(&self, s: &Sentence, given: &str) -> String {
        let called = |at: &Range<usize>| format!("({}){given}", &self.source[at.clone()]);
        let of_all = |sign: &str| {
            let all = s.parts.iter().map(|t| match &t.is {
                Is::Sentence(s) => self.asked(s, given),
                _ => called(&t.at),
            });
            all.collect::<Vec<_>>().join(sign)
        };
        match (s.name.as_str(), s.parts.is_empty()) {
            ("", _) => return called(&s.at),
            ("any", true) => return "false".into(),
            ("all" | "not", true) => return "true".into(),
            ("any", _) => return format!("({})", of_all(" or ")),
            ("all", _) => return format!("({})", of_all(" and ")),
            ("not", _) => return format!("not ({})", of_all(" or ")),
            ("chance", _) => return format!("random(100) <= {}", self.rest(&s.parts)),
            _ => {}
        }
        let is_sign = |t: &Term| matches!(&t.is, Is::Text(t) if SIGNS.contains(&t.as_str()));
        let (parts, than) = match s.parts.split_last_chunk::<2>() {
            Some((before, [sign, than])) if is_sign(sign) => (before, Some((sign, than))),
            _ => (&s.parts[..], None),
        };
        let row = api::rows().iter().find(|r| r.name == s.name && if parts.is_empty() { r.of == Of::Match } else { !matches!(r.of, Of::Global | Of::Job) });
        let (who, args) = parts.split_first().map_or(("match".into(), &[][..]), |(who, args)| (self.who(who), args));
        let counted = row.is_none() && words::find(&s.name).is_some();
        let is = match row {
            None if counted => {
                let area = if args.is_empty() { String::new() } else { format!(", {}", self.rest(args)) };
                format!("{who}:count({}{area})", quote(&s.name))
            }
            Some(r) if r.is_called() => format!("{who}{}{}({})", if who == "match" { "." } else { ":" }, s.name, self.rest(args)),
            _ if s.name == "time" => format!("{who}.time / minute"),
            _ => format!("{who}.{}", s.name),
        };
        let is_list = row.is_some_and(|r| r.gives == Gives::List);
        let is = if is_list { format!("#{is}") } else { is };
        let is_number = counted || is_list || row.is_some_and(|r| r.gives == Gives::Number);
        match than {
            Some((Term { is: Is::Text(sign), .. }, than)) => {
                let than_text = &self.source[than.at.clone()];
                let other = if than_text.starts_with("function") { called(&than.at) } else { than_text.to_owned() };
                format!("{is} {sign} {other}")
            }
            _ if is_number => format!("{is} > 0"),
            _ => is,
        }
    }

    fn done(&self, s: &Sentence) -> String {
        match (s.name.as_str(), s.parts.split_first()) {
            ("wait", _) => format!("wait({})", self.rest(&s.parts)),
            (name, Some((who, args))) => format!("{}:{name}({})", self.who(who), self.rest(args)),
            (name, None) => format!("match.{name}()"),
        }
    }
}

/// What two things can be compared with.
pub const SIGNS: [&str; 6] = ["<", ">", "<=", ">=", "==", "~="];

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = r#"-- a map
local me = player(1)
rule{
  name = "Help",  -- for the weak
  when = {
    { "soldiers", me, "<", 10 },  -- not enough
    { "any", { "time", ">", 20 }, { "alive", player(2) } }
  },
  does = { { "give", me, "swordsman", 5 }, function(e) print("x, y") end },
  pause = 10, times = -1,
}
if me.alive then
  rule{ on = { "building_lost", player = me }, does = { "give", "player", "board", 5 } }
end
print(rule)
"#;

    fn read(source: &str) -> Blocks<'_> {
        Blocks::read(source).unwrap()
    }

    #[test]
    fn everything_is_found() {
        let b = read(RULES);
        assert_eq!(b.blocks.len(), 2);
        let (one, two) = (&b.blocks[0], &b.blocks[1]);
        assert_eq!((one.line, two.line), (3, 13));
        assert_eq!(one.name.as_ref().map(|t| &t.is), Some(&Is::Text("Help".into())));
        assert_eq!([&one.pause, &one.times].map(|t| t.as_ref().unwrap().is.clone()), [Is::Number(10.0), Is::Number(-1.0)]);
        let when = &one.when.as_ref().unwrap().all;
        assert_eq!((when[0].name.as_str(), when[0].parts.len(), when[1].name.as_str()), ("soldiers", 3, "any"));
        assert_eq!((&when[0].parts[0].is, &RULES[when[0].parts[0].at.clone()]), (&Is::Code, "me"));
        let Is::Sentence(late) = &when[1].parts[0].is else { panic!("{when:?}") };
        assert_eq!((late.name.as_str(), &late.parts[1].is), ("time", &Is::Number(20.0)));
        let does = &one.does.as_ref().unwrap().all;
        assert_eq!((does[0].name.as_str(), does[1].name.as_str(), &RULES[does[1].at.clone()]), ("give", "", "function(e) print(\"x, y\") end"));
        let on = two.on.as_ref().unwrap();
        assert_eq!((&on.event.is, on.which[0].0.as_str(), &RULES[on.which[0].1.at.clone()]), (&Is::Text("building_lost".into()), "player", "me"));
        assert_eq!(two.does.as_ref().unwrap().all[0].parts.len(), 3);
        assert!(RULES[two.at.clone()].starts_with("rule{ on") && RULES[two.at.clone()].ends_with("5 } }"));
        assert!(Blocks::read("rule{ \"").is_err_and(|e| e.1 == 1));
        assert!(read("rule{ when = {").blocks.len() <= 1, "nobody has finished it");
    }

    /// What is different afterwards, as lines that went and came.
    fn changes(before: &str, after: &str) -> (Vec<String>, Vec<String>) {
        let lines = |a: &str, b: &str| a.lines().filter(|l| !b.lines().any(|o| o == *l)).map(|l| l.trim().to_owned()).collect();
        (lines(before, after), lines(after, before))
    }

    #[test]
    fn a_change_leaves_the_rest_alone() {
        let b = read(RULES);
        let (one, two) = (&b.blocks[0], &b.blocks[1]);
        let first = &one.when.as_ref().unwrap().all[0];
        let more = b.with(&first.parts[2].at, "12");
        assert_eq!(changes(RULES, &more), (vec!["{ \"soldiers\", me, \"<\", 10 },  -- not enough".into()], vec!["{ \"soldiers\", me, \"<\", 12 },  -- not enough".into()]));
        // one more, and one less
        let more = b.with_sentence(one, Side::When, "{ \"chance\", 30 }");
        assert!(more.contains("player(2) } },\n    { \"chance\", 30 }\n  },\n"), "{more}");
        let less = b.without_sentence(one, Side::When, 0);
        assert!(less.contains("when = {\n    { \"any\"") && !less.contains("not enough"), "{less}");
        let more = b.with_sentence(one, Side::Does, "{ \"win\", me }");
        assert!(more.contains("print(\"x, y\") end, { \"win\", me } },"), "{more}");
        let less = b.without_sentence(one, Side::Does, 1);
        assert!(less.contains("does = { { \"give\", me, \"swordsman\", 5 } },"), "{less}");
        let less = b.without_sentence(one, Side::Does, 0);
        assert!(less.contains("does = { function(e)"), "{less}");
        // what stands there without braces gets some
        let more = b.with_sentence(two, Side::Does, "{ \"wait\", 3 }");
        assert!(more.contains("does = { { \"give\", \"player\", \"board\", 5 }, { \"wait\", 3 } } }"), "{more}");
        let more = b.with_sentence(two, Side::When, "{ \"alive\", me }");
        assert!(more.contains("5 }, when = { { \"alive\", me } } }"), "{more}");
        // parts of the rule itself
        assert!(b.with_part(one, "pause", Some("3")).contains("  pause = 3, times = -1,\n"));
        assert!(b.with_part(one, "pause", None).contains("\n  times = -1,\n"));
        assert!(b.with_part(one, "times", None).contains("\n  pause = 10,\n"));
        assert!(b.with_part(one, "on", Some("\"attacked\"")).contains("times = -1,\n  on = \"attacked\",\n}"), "{}", b.with_part(one, "on", Some("\"attacked\"")));
        assert!(!b.with_part(one, "name", None).contains("Help"));
        // everything that comes out can be read again
        for text in [&more, &less, &b.without_block(one), &b.without_block(two)] {
            wusel_lua::globals("x", text.as_bytes()).unwrap();
        }
        assert_eq!(read(&b.without_block(one)).blocks.len(), 1);
        assert!(b.without_block(one).contains("player(1)\nif me.alive"));
    }

    #[test]
    fn new_ones() {
        let one = with_new("", "rule{ does = {} }");
        assert_eq!(one, "rule{ does = {} }\n");
        let b = read(&one);
        let more = b.with_sentence(&b.blocks[0], Side::Does, "{ \"win\", player(1) }");
        assert_eq!(more, "rule{ does = { { \"win\", player(1) } } }\n");
        assert_eq!(with_new(&more, "rule{}"), format!("{}\n\nrule{{}}\n", more.trim_end()));
        assert_eq!(quote("a \"b\"\\\n"), "\"a \\\"b\\\"\\\\\\n\"");
        let empty = "rule{}\n";
        let b = read(empty);
        assert_eq!(b.with_part(&b.blocks[0], "pause", Some("2")), "rule{ pause = 2 }\n");
    }

    #[test]
    fn as_ordinary_lines() {
        let b = read(RULES);
        let code = b.as_code(&b.blocks[0]);
        for line in [
            "\n-- Help\ndo\n  local rests, left = 0, -1\n  every(1, function()\n    if match.time < rests or left < 1 then return end\n",
            "    if not (me:count(\"soldiers\") < 10) then return end\n",
            "    if not ((match.time / minute > 20 or player(2).alive)) then return end\n",
            "    rests, left = match.time + 10 * minute, left - 1\n    me:give(\"swordsman\", 5)\n    local own = function(e) print(\"x, y\") end\n    own()\n  end)\nend\n",
        ] {
            assert!(code.contains(line), "{line}\n---\n{code}");
        }
        let code = b.as_code(&b.blocks[1]);
        assert!(code.contains("  do\n    on(\"building_lost\", { player = me }, function(e)\n      e.player:give(\"board\", 5)\n    end)\n  end\nend"), "{code}");
        for text in [&code, &b.as_code(&b.blocks[0])] {
            wusel_lua::globals("x", text.as_bytes()).unwrap();
        }
    }
}
