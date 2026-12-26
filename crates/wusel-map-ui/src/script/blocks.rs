// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules of a script, "when … then …", for those who do not want to write. They are the
//! `rule{…}` in its text: whatever is changed here changes exactly that part of it.

use super::{View, Writing};
use crate::{acts::Do, desk::Desk, pages::Sheet, words::Words};
use std::rc::Rc;
use wusel_match::{
    GameId,
    script::{
        blocks::{Block, Blocks, Is, SIGNS, Sentence, Side, Term, in_languages, quote, with_new},
        events::EventKind,
        words,
    },
};
use wusel_ui::{
    node::{Sign, id},
    page::{Body, Entry, Item, Items, Page, Rank, Value},
};

/// What a sentence can be about, for both sides. Everything else is code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Form {
    #[default]
    Count,
    Time,
    Chance,
    Give,
    Take,
    Create,
    Forbid,
    Allow,
    Say,
    Win,
    Lose,
    Wait,
    Code,
}

const WHEN: [Form; 4] = [Form::Count, Form::Time, Form::Chance, Form::Code];
const DOES: [Form; 10] =
    [Form::Say, Form::Give, Form::Take, Form::Create, Form::Forbid, Form::Allow, Form::Win, Form::Lose, Form::Wait, Form::Code];

/// Words that are offered at once.
const MANY: usize = 60;

impl Form {
    pub fn of(side: Side) -> &'static [Form] {
        if side == Side::When { &WHEN } else { &DOES }
    }

    /// As it stands in a script.
    fn name(self) -> &'static str {
        match self {
            Form::Count => "count",
            Form::Time => "time",
            Form::Chance => "chance",
            Form::Give => "give",
            Form::Take => "take",
            Form::Create => "create",
            Form::Forbid => "forbid",
            Form::Allow => "allow",
            Form::Say => "say",
            Form::Win => "win",
            Form::Lose => "lose",
            Form::Wait => "wait",
            Form::Code => "code",
        }
    }

    fn has_who(self) -> bool {
        !matches!(self, Form::Time | Form::Chance | Form::Wait | Form::Code)
    }

    fn has_what(self) -> bool {
        matches!(self, Form::Count | Form::Give | Form::Take | Form::Create | Form::Forbid | Form::Allow)
    }

    fn has_sign(self) -> bool {
        matches!(self, Form::Count | Form::Time)
    }

    fn has_area(self) -> bool {
        matches!(self, Form::Count | Form::Create)
    }

    /// From, to and step of its number.
    fn number(self) -> Option<(i64, i64, i64)> {
        match self {
            Form::Count => Some((0, 100, 1)),
            Form::Time => Some((0, 120, 1)),
            Form::Chance => Some((1, 100, 1)),
            Form::Give | Form::Take | Form::Create => Some((1, 100, 1)),
            Form::Wait => Some((1, 300, 1)),
            _ => None,
        }
    }

    /// Whether a word can stand there.
    fn takes(self, what: &words::What, game: GameId) -> bool {
        what.is_in(game)
            && match self {
                Form::Give | Form::Take => what.has_goods(),
                Form::Create => what.has_units(),
                Form::Forbid | Form::Allow => what.has_houses() || what.has_units() || what.has_goods(),
                _ => true,
            }
    }
}

/// A sentence in parts.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Draft {
    pub form: Form,
    /// As Lua writes it: `player(1)`, `players`; `"player"` with its quotes is the one of the event.
    pub who: String,
    pub what: String,
    pub area: Option<String>,
    /// Of [`SIGNS`].
    pub sign: usize,
    pub number: i64,
    /// What is said, or the code.
    pub text: String,
    /// What is said in all languages, and which of them `text` is; nothing for a plain text.
    pub texts: Vec<(String, String)>,
    pub main: usize,
}

impl Default for Draft {
    fn default() -> Self {
        Draft {
            form: Form::Count,
            who: "player(1)".into(),
            what: "soldiers".into(),
            area: None,
            sign: 0,
            number: 10,
            text: String::new(),
            texts: Vec::new(),
            main: 0,
        }
    }
}

impl Draft {
    /// What a new sentence begins with.
    fn new(side: Side, words: &Words) -> Draft {
        match side {
            Side::When => Draft::default(),
            Side::Does => Draft {
                form: Form::Say,
                who: "players".into(),
                what: "board".into(),
                number: 5,
                text: words.say("map-script-hello"),
                ..Draft::default()
            },
        }
    }

    /// Another kind of sentence, with something that fits.
    fn turn(&mut self, form: Form, game: GameId) {
        if let Some((from, to, _)) = form.number().filter(|_| form != self.form) {
            self.number = match form {
                Form::Time => 10,
                Form::Chance => 50,
                Form::Wait => 5,
                _ => self.number.clamp(from, to),
            };
        }
        if form == Form::Time {
            self.sign = 1;
        }
        self.form = form;
        let fits = |w: &str| words::find(w).is_some_and(|w| form.takes(&w.what, game));
        if form.has_what() && !fits(&self.what) {
            let usual = ["board", "swordsman", "soldiers", "castle"].into_iter().find(|w| fits(w));
            let first = || words::all().iter().find(|w| form.takes(&w.what, game)).map(|w| w.name.as_str());
            self.what = usual.or_else(first).unwrap_or_default().into();
        }
    }

    /// The sentence as it stands in the script.
    pub fn code(&self) -> String {
        let (who, what, n) = (&self.who, quote(&self.what), self.number);
        let area = self.area.as_ref().map(|a| format!("area({})", quote(a)));
        match self.form {
            Form::Count => {
                format!("{{ {what}, {who}{}, \"{}\", {n} }}", area.map(|a| format!(", {a}")).unwrap_or_default(), SIGNS[self.sign])
            }
            Form::Time => format!("{{ \"time\", \"{}\", {n} }}", SIGNS[self.sign]),
            Form::Chance => format!("{{ \"chance\", {n} }}"),
            Form::Wait => format!("{{ \"wait\", {n} }}"),
            Form::Give | Form::Take => format!("{{ \"{}\", {who}, {what}, {n} }}", self.form.name()),
            Form::Create => format!("{{ \"create\", {who}, {what}, {n}{} }}", area.map(|a| format!(", {a}.center")).unwrap_or_default()),
            Form::Forbid | Form::Allow => format!("{{ \"{}\", {who}, {what} }}", self.form.name()),
            Form::Say if self.texts.is_empty() => format!("{{ \"say\", {who}, {} }}", quote(&self.text)),
            Form::Say => {
                let all =
                    self.texts.iter().enumerate().map(|(n, (l, t))| (l.as_str(), if n == self.main { &self.text } else { t }.as_str()));
                format!("{{ \"say\", {who}, {} }}", in_languages(all))
            }
            Form::Win | Form::Lose => format!("{{ \"{}\", {who} }}", self.form.name()),
            Form::Code => self.text.clone(),
        }
    }

    /// The parts of a sentence; what has no form of its own is code.
    pub fn read(source: &str, s: &Sentence, side: Side) -> Draft {
        let code = || Draft { form: Form::Code, text: source[s.at.clone()].to_string(), ..Draft::default() };
        Self::parts(source, s, side).unwrap_or_else(code)
    }

    fn parts(source: &str, s: &Sentence, side: Side) -> Option<Draft> {
        let whole = |t: &Term| match t.is {
            Is::Number(n) if n.fract() == 0.0 && n.abs() < 1e9 => Some(n as i64),
            _ => None,
        };
        let text = |t: &Term| if let Is::Text(t) = &t.is { Some(t.clone()) } else { None };
        let sign = |t: &Term| text(t).and_then(|t| SIGNS.iter().position(|s| *s == t));
        let who = |t: &Term| matches!(t.is, Is::Code | Is::Text(_)).then(|| source[t.at.clone()].to_string());
        // `area("hill")`, with something behind it
        let area = |t: &Term, tail: &str| {
            let inner = source[t.at.clone()].strip_prefix("area(\"")?.strip_suffix(tail)?.strip_suffix("\")")?;
            (!inner.contains(['"', '\\'])).then(|| inner.to_string())
        };
        let base = Draft { text: String::new(), ..Draft::default() };
        if side == Side::When {
            return match (s.name.as_str(), &s.parts[..]) {
                ("time", [is, n]) => Some(Draft { form: Form::Time, sign: sign(is)?, number: whole(n)?, ..base }),
                ("chance", [n]) => Some(Draft { form: Form::Chance, number: whole(n)?, ..base }),
                (what, [of, rest @ .., is, n]) if words::find(what).is_some() => {
                    let area = match rest {
                        [] => None,
                        [a] => Some(area(a, "")?),
                        _ => return None,
                    };
                    Some(Draft { form: Form::Count, who: who(of)?, what: what.into(), area, sign: sign(is)?, number: whole(n)?, ..base })
                }
                _ => None,
            };
        }
        let form = DOES.into_iter().find(|f| f.name() == s.name && *f != Form::Code)?;
        let draft = match (form, &s.parts[..]) {
            (Form::Wait, [n]) => Draft { number: whole(n)?, ..base },
            (Form::Win | Form::Lose, [of]) => Draft { who: who(of)?, ..base },
            (Form::Say, [of, t]) => match &t.is {
                Is::Worded(all) => {
                    let main = all.iter().position(|a| a.0 == "en").unwrap_or(0);
                    Draft { who: who(of)?, text: all[main].1.clone(), texts: all.clone(), main, ..base }
                }
                _ => Draft { who: who(of)?, text: text(t)?, ..base },
            },
            (Form::Forbid | Form::Allow, [of, what]) => Draft { who: who(of)?, what: text(what)?, ..base },
            (Form::Give | Form::Take | Form::Create, [of, what, n]) => {
                Draft { who: who(of)?, what: text(what)?, number: whole(n)?, ..base }
            }
            (Form::Create, [of, what, n, at]) => {
                Draft { who: who(of)?, what: text(what)?, number: whole(n)?, area: Some(area(at, ".center")?), ..base }
            }
            _ => return None,
        };
        Some(Draft { form, ..draft })
    }

    /// The sentence for people.
    pub fn told(&self, words: &Words, player: impl Fn(u8) -> String) -> String {
        if self.form == Form::Code {
            return self.text.split_whitespace().collect::<Vec<_>>().join(" ");
        }
        let key = format!("map-script-told-{}{}", self.form.name(), if self.area.is_some() && self.form.has_area() { "-in" } else { "" });
        let sign = words.say(&format!("map-script-sign-{}", self.sign));
        let what = words::say(&self.what, words.language());
        let who = who_is(&self.who, words, player);
        // (inside a sentence "everybody" has a small letter, names keep theirs)
        let who = if self.who.starts_with(['p', '"']) && !self.who.starts_with("player(") { begun(&who, false) } else { who };
        let gaps = [
            ("who", who),
            ("what", what),
            ("sign", sign),
            ("n", self.number.to_string()),
            ("area", self.area.clone().unwrap_or_default()),
            ("text", self.text.clone()),
        ];
        let gaps: Vec<(&str, &str)> = gaps.iter().map(|(k, v)| (*k, v.as_str())).collect();
        words.fill(&key, &gaps)
    }
}

/// Everybody a rule can mean, as Lua writes them.
const TOGETHER: [(&str, &str); 3] = [("players", "all"), ("players.people", "people"), ("players.computers", "computers")];

fn who_is(who: &str, words: &Words, player: impl Fn(u8) -> String) -> String {
    let number = who.strip_prefix("player(").and_then(|w| w.strip_suffix(')')).and_then(|n| n.parse().ok());
    if let Some(n) = number {
        return player(n);
    }
    match TOGETHER.iter().find(|t| t.0 == who) {
        Some(t) => words.say(&format!("map-script-who-{}", t.1)),
        None => match who.trim_matches('"') {
            part @ ("player" | "by" | "from") if who.starts_with('"') => words.say(&format!("map-script-who-event-{part}")),
            _ => who.to_string(),
        },
    }
}

/// A line of a rule: what stands there.
fn number_of(t: &Option<Term>) -> Option<f64> {
    match t.as_ref()?.is {
        Is::Number(n) => Some(n),
        _ => None,
    }
}

impl Writing {
    /// The rules, or why they cannot be read and in which line.
    fn rules(&self) -> Result<Blocks<'_>, (String, u32)> {
        Blocks::read(self.text.text())
    }
}

/// With a capital letter at the beginning, as a line of its own has it, or a small one.
fn begun(text: &str, is_large: bool) -> String {
    let mut all = text.chars();
    let Some(c) = all.next() else { return String::new() };
    if is_large { c.to_uppercase().chain(all).collect() } else { c.to_lowercase().chain(all).collect() }
}

impl Desk {
    /// The page while the text cannot be read.
    pub(super) fn unread(&mut self, p: Page, why: &str, line: u32) -> Page {
        let text = self.words.fill("map-script-line-says", &[("n", &line.to_string()), ("text", why)]);
        let acts = vec![Item { rank: Rank::Main, ..self.item("script-mistake", Some(Sign::Brush), Do::ScriptLine(line)) }];
        let title = self.words.say("map-script-unread");
        p.with("story", Body::Story { title: title.into(), text: text.into(), pic: None })
            .with("act", Body::Items(Items::new("rules", acts)))
    }

    fn told_rule(&self, b: &Block, source: &str) -> String {
        let say = |s: &Sentence, side| Draft::read(source, s, side).told(&self.words, |n| self.player_name(n));
        let all = |l: &Option<wusel_match::script::blocks::List>, side| -> Vec<String> {
            l.iter().flat_map(|l| &l.all).map(|s| say(s, side)).collect()
        };
        let mut when = all(&b.when, Side::When);
        if let Some(on) = &b.on {
            when.insert(0, self.event_said(on.event_name()));
        }
        let when = if when.is_empty() { self.words.say("map-script-always") } else { when.join("; ") };
        self.words.fill("map-script-told", &[("when", &when), ("then", &all(&b.does, Side::Does).join("; "))])
    }

    fn event_said(&self, name: &str) -> String {
        match EventKind::named(name) {
            Some(e) => self.words.say(&format!("map-script-event-{}", e.name().replace('_', "-"))),
            None => name.to_string(),
        }
    }

    pub(super) fn rules_page(&mut self) -> Page {
        let p = Page::new("rules", "script", &self.words.say("map-script-rules")).back(&self.words.say("map-back"));
        let Some(w) = &self.writing else { return p };
        let source = w.text.text().to_string();
        let blocks = match Blocks::read(&source) {
            Ok(b) => b,
            Err((why, line)) => return self.unread(p, &why, line),
        };
        let mut lines = Vec::new();
        for (n, b) in blocks.blocks.iter().enumerate() {
            let name = rule_name(b).unwrap_or_else(|| self.words.fill("map-script-rule-n", &[("n", &(n + 1).to_string())]));
            let id = self.does(&format!("rule:{n}"), Do::Script(View::Rule(n)));
            lines.push(Entry::new(id, &name, &self.told_rule(b, &source), Value::Press("".into())));
        }
        // (what somebody has written by hand stays as it is)
        let mut rest = source.clone();
        blocks.blocks.iter().rev().for_each(|b| rest.replace_range(b.at.clone(), ""));
        let own = rest.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with("--")).count();
        if own > 0 {
            let name = self.words.fill("map-script-own-code", &[("n", &own.to_string())]);
            let id = self.does("own code", Do::Script(View::Text));
            lines.push(Entry::new(id, &name, &self.words.say("map-script-own-code-help"), Value::Press("".into())));
        }
        let acts = vec![
            Item { rank: Rank::Main, ..self.item("script-new-rule", Some(Sign::Plus), Do::NewRule) },
            self.small_item("script-text", Sign::Keyboard, Do::Script(View::Text)),
            self.small_item("script-try", Sign::Play, Do::Try),
        ];
        let p = if lines.is_empty() {
            let text = self.words.say("map-script-no-rules");
            p.with("story", Body::Story { title: "".into(), text: text.into(), pic: None })
        } else {
            p.with("main", Body::Options(lines.into()))
        };
        p.with("act", Body::Items(Items::new("rules", acts))).with("help", Body::Explain(2))
    }

    pub(super) fn rule_page(&mut self, n: usize) -> Page {
        let p = Page::new("rule", "script", &self.words.fill("map-script-rule-n", &[("n", &(n + 1).to_string())]))
            .back(&self.words.say("map-back"));
        let Some(w) = &self.writing else { return p };
        let source = w.text.text().to_string();
        let blocks = match Blocks::read(&source) {
            Ok(b) => b,
            Err((why, line)) => return self.unread(p, &why, line),
        };
        let Some(b) = blocks.blocks.get(n) else { return p };
        let mut lines = vec![self.typed_line("script-name", Do::RuleName(n), rule_name(b).unwrap_or_default(), 60)];
        lines.push(self.head("script-when"));
        let event = b.on.as_ref().map(|on| on.event_name().to_string());
        let begins = match &event {
            Some(e) => self.event_said(e),
            None => self.words.say("map-script-each-second"),
        };
        lines.push(self.entry("script-on", Do::Script(View::Events(n)), Value::Press(begins.into())));
        for side in [Side::When, Side::Does] {
            if side == Side::Does {
                lines.push(self.head("script-then"));
            }
            let list = if side == Side::When { &b.when } else { &b.does };
            for (i, s) in list.iter().flat_map(|l| &l.all).enumerate() {
                let told = begun(&Draft::read(&source, s, side).told(&self.words, |n| self.player_name(n)), true);
                let id =
                    self.does(&format!("sentence:{}:{i}", usize::from(side == Side::Does)), Do::Sentence { rule: n, side, n: Some(i) });
                lines.push(Entry::new(id, &told, &self.words.say("map-script-sentence-help"), Value::Press("".into())));
            }
            let key = if side == Side::When { "script-more-when" } else { "script-more-does" };
            lines.push(self.press_line(key, Do::Sentence { rule: n, side, n: None }));
        }
        lines.push(self.head("script-how-often"));
        let usual = if b.on.is_some() { 0.0 } else { 1.0 };
        let (pause, times) = (number_of(&b.pause).unwrap_or(usual), number_of(&b.times).unwrap_or(0.0));
        let most = |v: f64, to: f32| to.max(v as f32);
        let v = Value::Slider { v: pause as f32, from: 0.0, to: most(pause, 60.0), step: 1.0, unit: " ".into() };
        lines.push(self.entry("script-pause", Do::RulePause(n), v));
        let v = Value::Slider { v: times as f32, from: 0.0, to: most(times, 20.0), step: 1.0, unit: " ".into() };
        lines.push(self.entry("script-times", Do::RuleTimes(n), v));
        let line = b.line;
        let acts = vec![
            self.small_item("script-show", Sign::Eye, Do::ScriptLine(line)),
            self.small_item("script-as-code", Sign::Keyboard, Do::RuleAsCode(n)),
            self.small_item("script-no-rule", Sign::Cross, Do::NoRule(n)),
        ];
        p.with("main", Body::Options(lines.into())).with("act", Body::Items(Items::new("rule", acts))).with("help", Body::Explain(2))
    }

    /// Everybody a sentence of this rule can mean, and who it is now.
    fn whos(&self, rule: usize, now: &str) -> (Vec<String>, usize) {
        let players = self.ed.doc().info().players.len().max(1);
        let mut all: Vec<String> = (1..=players).map(|n| format!("player({n})")).collect();
        all.extend(TOGETHER.iter().map(|t| t.0.to_string()));
        let on = self.writing.as_ref().and_then(|w| {
            let blocks = w.rules().ok()?;
            EventKind::named(blocks.blocks.get(rule)?.on.as_ref()?.event_name())
        });
        let parts = on.into_iter().flat_map(|e| e.fields()).filter(|f| matches!(**f, "player" | "by" | "from"));
        all.extend(parts.map(|f| format!("\"{f}\"")));
        let at = all.iter().position(|w| w == now).unwrap_or_else(|| {
            all.push(now.to_string());
            all.len() - 1
        });
        (all, at)
    }

    pub(super) fn sentence_page(&mut self, rule: usize, side: Side, n: Option<usize>) -> Page {
        let title = self.words.say(if side == Side::When { "map-script-condition" } else { "map-script-deed" });
        let p = Page::new("sentence", "script", &title).back(&self.words.say("map-back"));
        let Some(w) = &self.writing else { return p };
        let d = w.draft.clone();
        let forms = Form::of(side);
        let names: Vec<&str> = forms.iter().map(|f| f.name()).collect();
        let v = self.choice("script-form", &names, forms.iter().position(|f| *f == d.form).unwrap_or(0));
        let mut lines = vec![self.entry("script-form", Do::Draft("form"), v)];
        if d.form.has_who() {
            let (all, at) = self.whos(rule, &d.who);
            let names = all.iter().map(|w| Rc::from(who_is(w, &self.words, |n| self.player_name(n)))).collect();
            lines.push(self.entry("script-who", Do::Draft("who"), Value::Choice { names, at }));
        }
        if d.form.has_what() {
            let name = words::say(&d.what, self.words.language());
            lines.push(self.entry("script-what", Do::Script(View::Words { rule, side, n }), Value::Press(name.into())));
        }
        let areas = self.script_areas();
        if d.form.has_area() && !areas.is_empty() {
            let mut names: Vec<Rc<str>> = vec![self.words.say("map-script-everywhere").into()];
            names.extend(areas.iter().map(|a| Rc::from(a.as_str())));
            let at = d.area.as_ref().and_then(|a| areas.iter().position(|x| x == a)).map_or(0, |n| n + 1);
            lines.push(self.entry("script-where", Do::Draft("area"), Value::Choice { names, at }));
        }
        if d.form.has_sign() {
            let names = (0..SIGNS.len()).map(|n| Rc::from(self.words.say(&format!("map-script-sign-{n}")))).collect();
            lines.push(self.entry("script-sign", Do::Draft("sign"), Value::Choice { names, at: d.sign }));
        }
        if let Some((from, to, step)) = d.form.number() {
            let key = match d.form {
                Form::Time => "script-minutes",
                Form::Wait => "script-seconds",
                Form::Chance => "script-percent",
                _ => "script-number",
            };
            let v =
                Value::Slider { v: d.number as f32, from: from as f32, to: to.max(d.number) as f32, step: step as f32, unit: " ".into() };
            lines.push(self.entry(key, Do::Draft("number"), v));
        }
        match d.form {
            Form::Say => lines.push(self.typed_line("script-says", Do::Draft("text"), d.text.clone(), 300)),
            Form::Code => lines.push(self.typed_line("script-code", Do::Draft("text"), d.text.clone(), 900)),
            _ => {}
        }
        let told = begun(&d.told(&self.words, |n| self.player_name(n)), true);
        let mut acts = vec![Item { rank: Rank::Main, ..self.item("script-take", Some(Sign::Check), Do::TakeSentence { rule, side, n }) }];
        if let Some(n) = n {
            acts.push(self.small_item("script-no-sentence", Sign::Cross, Do::NoSentence { rule, side, n }));
        }
        p.with("main", Body::Options(lines.into()))
            .with("story", Body::Story { title: "".into(), text: told.replace('*', "\\*").into(), pic: None })
            .with("act", Body::Items(Items::new("sentence", acts)))
    }

    /// Every word that can stand in the sentence.
    pub(super) fn words_page(&mut self) -> Page {
        let p = Page::new("script words", "things", &self.words.say("map-script-what")).back(&self.words.say("map-back"));
        let (language, game) = (self.words.language().to_string(), self.script_games()[0]);
        let Some(w) = &self.writing else { return p };
        let (form, now) = (w.draft.form, w.draft.what.clone());
        let wanted = self.search.trim().to_lowercase();
        let mut there: Vec<(String, &'static str)> =
            words::all().iter().filter(|w| form.takes(&w.what, game)).map(|w| (words::say(&w.name, &language), w.name.as_str())).collect();
        there.retain(|(said, name)| wanted.is_empty() || said.to_lowercase().contains(&wanted) || name.contains(&wanted));
        // what all games call the same comes first; and what has such a name needs no other one
        there.retain(|(_, name)| !name.contains(':') || *name == now || !wanted.is_empty() || words::common_name(name) == *name);
        there.sort_by_cached_key(|w| (w.1 != now, w.1.contains(':'), w.0.to_lowercase()));
        // (two words can have one name: then their own ones tell them apart)
        let twice = |said: &str| there.iter().filter(|w| w.0 == *said).count() > 1;
        let mut list = Vec::new();
        for (n, (said, name)) in there.iter().take(MANY).enumerate() {
            let id = self.does(&format!("word:{n}"), Do::Word(name));
            let note = if twice(said) { *name } else { "" };
            list.push(Item { note: note.into(), sign: (*name == now).then_some(Sign::Check), ..Item::new(id, said) });
        }
        let search = id("search");
        self.acts.insert(search, Do::More);
        let hint = self.words.say("map-search");
        let p = p.with("search", Body::Search { id: search, text: self.search.as_str().into(), hint: hint.into() });
        if list.is_empty() {
            let text = self.words.say("map-nothing-found");
            return p.with("story", Body::Story { title: text.into(), text: "".into(), pic: None });
        }
        p.with("main", Body::Items(Items::new("script words", list)))
    }

    /// What a rule can wait for.
    pub(super) fn events_page(&mut self, rule: usize) -> Page {
        let p = Page::new("script events", "script", &self.words.say("map-script-on")).back(&self.words.say("map-back"));
        let mut lines = Vec::new();
        let id = self.does("event:0", Do::RuleOn(rule, None));
        lines.push(Entry::new(
            id,
            &self.words.say("map-script-each-second"),
            &self.words.say("map-script-each-second-help"),
            Value::Press("".into()),
        ));
        for (n, e) in EventKind::ALL.iter().enumerate() {
            let id = self.does(&format!("event:{}", n + 1), Do::RuleOn(rule, Some(*e)));
            let help = e.says_in(self.words.language()).replace('`', "");
            lines.push(Entry::new(id, &self.event_said(e.name()), &help, Value::Press("".into())));
        }
        p.with("main", Body::Options(lines.into())).with("help", Body::Explain(2))
    }

    // ---- changes ----

    /// Changes the script by its rules.
    fn change_rules(&mut self, f: impl FnOnce(&Blocks) -> Option<String>) {
        let new = self.writing.as_ref().and_then(|w| f(&w.rules().ok()?));
        if let Some(new) = new {
            self.change_script(|t| t.become_text(&new));
        }
    }

    pub(crate) fn new_rule(&mut self) {
        let Some(w) = &self.writing else { return };
        let n = w.rules().map_or(0, |b| b.blocks.len());
        let name = quote(&self.words.fill("map-script-rule-n", &[("n", &(n + 1).to_string())]));
        let says = quote(&self.words.say("map-script-hello"));
        let rule = format!(
            "rule{{\n  name = {name},\n  when = {{\n    {{ \"time\", \">\", 1 }},\n  }},\n  does = {{\n    {{ \"say\", players, {says} }},\n  }},\n  times = 1,\n}}"
        );
        let new = with_new(w.text.text(), &rule);
        self.change_script(|t| t.become_text(&new));
        self.show(Sheet::Script(View::Rule(n)));
    }

    /// Opens a sentence, or begins one.
    pub(crate) fn open_sentence(&mut self, rule: usize, side: Side, n: Option<usize>) {
        let mut draft = Draft::new(side, &self.words);
        if let (Some(w), Some(n)) = (&self.writing, n)
            && let Ok(blocks) = w.rules()
            && let Some(b) = blocks.blocks.get(rule)
            && let Some(s) = (if side == Side::When { &b.when } else { &b.does }).as_ref().and_then(|l| l.all.get(n))
        {
            draft = Draft::read(w.text.text(), s, side);
        }
        if let Some(w) = &mut self.writing {
            w.draft = draft;
        }
        self.show(Sheet::Script(View::Sentence { rule, side, n }));
    }

    pub(crate) fn set_draft(&mut self, part: &str, v: f32) {
        let game = self.script_games()[0];
        let areas = self.script_areas();
        let Some(Sheet::Script(View::Sentence { rule, side, .. })) = self.sheets.last().cloned() else { return };
        let whos = self.writing.as_ref().map(|w| self.whos(rule, &w.draft.who).0).unwrap_or_default();
        let Some(w) = &mut self.writing else { return };
        let (d, n) = (&mut w.draft, v.max(0.0).round() as usize);
        match part {
            "form" => d.turn(Form::of(side)[n.min(Form::of(side).len() - 1)], game),
            "who" => d.who = whos.get(n).cloned().unwrap_or_default(),
            "area" => d.area = n.checked_sub(1).and_then(|n| areas.get(n)).cloned(),
            "sign" => d.sign = n.min(SIGNS.len() - 1),
            _ => d.number = n as i64,
        }
        self.fresh = true;
    }

    pub(crate) fn say_draft(&mut self, text: String) {
        if let Some(w) = &mut self.writing {
            w.draft.text = text;
        }
        self.fresh = true;
    }

    pub(crate) fn take_word(&mut self, word: &str) {
        if let Some(w) = &mut self.writing {
            w.draft.what = word.into();
        }
        self.close_top();
    }

    /// The sentence goes into the rule.
    pub(crate) fn take_sentence(&mut self, rule: usize, side: Side, n: Option<usize>) {
        let Some(code) = self.writing.as_ref().map(|w| w.draft.code()) else { return };
        // (code that nobody can read would take all rules off the page)
        if Blocks::read(&code).is_err() || code.trim().is_empty() {
            return self.tell("map-script-bad-code");
        }
        self.change_rules(|b| {
            let r = b.blocks.get(rule)?;
            let list = if side == Side::When { &r.when } else { &r.does };
            Some(match n.and_then(|n| list.as_ref()?.all.get(n)) {
                Some(s) => b.with(&s.at, &code),
                None => b.with_sentence(r, side, &code),
            })
        });
        self.close_top();
    }

    pub(crate) fn no_sentence(&mut self, rule: usize, side: Side, n: usize) {
        self.change_rules(|b| Some(b.without_sentence(b.blocks.get(rule)?, side, n)));
        self.close_top();
    }

    pub(crate) fn no_rule(&mut self, n: usize) {
        self.change_rules(|b| Some(b.without_block(b.blocks.get(n)?)));
        self.close_top();
    }

    pub(crate) fn rule_as_code(&mut self, n: usize) {
        let line = self.writing.as_ref().and_then(|w| Some(w.rules().ok()?.blocks.get(n)?.line));
        self.change_rules(|b| Some(b.as_code(b.blocks.get(n)?)));
        if let Some(line) = line {
            self.close_top();
            self.show_line_of_script(line);
        }
    }

    /// Its name, or how often it does something.
    pub(crate) fn set_rule(&mut self, n: usize, part: &str, words: Option<String>) {
        self.change_rules(|b| Some(b.with_part(b.blocks.get(n)?, part, words.as_deref())));
        self.fresh = true;
    }

    pub(crate) fn name_rule(&mut self, n: usize, name: &str) {
        self.set_rule(n, "name", (!name.is_empty()).then(|| quote(name)));
    }

    /// `pause` or `times`; what is usual is not written.
    pub(crate) fn set_rule_number(&mut self, n: usize, part: &str, v: usize) {
        let waits = self.writing.as_ref().and_then(|w| Some(w.rules().ok()?.blocks.get(n)?.on.is_some()));
        let usual = usize::from(part == "pause" && waits == Some(false));
        self.set_rule(n, part, (v != usual).then(|| v.to_string()));
    }

    pub(crate) fn rule_on(&mut self, n: usize, event: Option<EventKind>) {
        self.set_rule(n, "on", event.map(|e| quote(e.name())));
        self.close_top();
    }

    pub(crate) fn show_line_of_script(&mut self, line: u32) {
        if let Some(w) = &mut self.writing {
            w.text.show_line(line as usize);
        }
        self.open_script(View::Text);
    }
}

fn rule_name(b: &Block) -> Option<String> {
    match &b.name.as_ref()?.is {
        Is::Text(t) if !t.trim().is_empty() => Some(t.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULE: &str = r#"rule{
  when = { { "soldiers", player(1), area("hill"), "<", 10 }, { "time", ">", 20 }, { "chance", 30 }, { "alive", me }, function() return x end, { "board", "player", ">=", 3 } },
  does = { { "give", players, "board", 5 }, { "create", player(2), "swordsman", 3, area("hill").center }, { "say", players, "He said \"no\"" }, { "say", me, text{ de = "Ja", en = "Yes", ["zh-Hans"] = "是" } },
    { "win", player(1) }, { "wait", 5 }, { "forbid", player(1), "castle" }, { "give", me, "board", 5, place(1, 2) }, { "look", player(1), player(2).start } },
}"#;

    /// Whatever has a form comes out of it as it went in, and the rest stays code.
    #[test]
    fn forms_and_code() {
        let blocks = Blocks::read(RULE).unwrap();
        let b = &blocks.blocks[0];
        let read = |side| -> Vec<Draft> {
            let list = if side == Side::When { &b.when } else { &b.does };
            list.as_ref()
                .unwrap()
                .all
                .iter()
                .map(|s| (Draft::read(RULE, s, side), &RULE[s.at.clone()]))
                .map(|(d, code)| {
                    assert_eq!(d.code(), code);
                    d
                })
                .collect()
        };
        use Form::*;
        assert_eq!(read(Side::When).iter().map(|d| d.form).collect::<Vec<_>>(), [Count, Time, Chance, Code, Code, Count]);
        assert_eq!(read(Side::Does).iter().map(|d| d.form).collect::<Vec<_>>(), [Give, Create, Say, Say, Win, Wait, Forbid, Code, Code]);
        assert_eq!((read(Side::When)[0].area.as_deref(), read(Side::Does)[2].text.as_str()), (Some("hill"), "He said \"no\""));
        assert_eq!((read(Side::Does)[3].text.as_str(), read(Side::Does)[3].main), ("Yes", 1));
    }

    #[test]
    fn sentences_for_people() {
        let words = Words::new("en", Rc::new(|_| None));
        let told = |d: Draft| d.told(&words, |n| format!("Player {n}"));
        let d = Draft { area: Some("hill".into()), ..Draft::default() };
        let said = told(d.clone());
        assert!(["Player 1", "10", "hill"].iter().all(|w| said.contains(w)) && !said.contains(['{', '$']), "{said}");
        let said = told(Draft { form: Form::Say, who: "players".into(), text: "Hello".into(), ..Draft::default() });
        assert!(said.contains("everybody") && said.contains("Hello"), "{said}");
        for form in WHEN.into_iter().chain(DOES).filter(|f| *f != Form::Code) {
            for who in ["player(2)", "players", "players.people", "players.computers", "\"player\"", "\"by\"", "me"] {
                let said = told(Draft { form, who: who.into(), text: "hello".into(), ..d.clone() });
                assert!(!said.contains(['{', '$']) && !said.contains("map-"), "{form:?} {who}: {said}");
            }
        }
    }

    #[test]
    fn another_form_has_what_fits() {
        for game in [GameId::S1, GameId::S2, GameId::S3, GameId::S4, GameId::Wl] {
            let mut d = Draft::default();
            for form in WHEN.into_iter().chain(DOES) {
                d.turn(form, game);
                if form.has_what() {
                    let w = words::find(&d.what).unwrap_or_else(|| panic!("{game:?} {form:?}: {}", d.what));
                    assert!(form.takes(&w.what, game), "{game:?} {form:?}: {}", d.what);
                }
                if let Some((from, to, _)) = form.number() {
                    assert!((from..=to).contains(&d.number));
                }
            }
        }
    }
}
