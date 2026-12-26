// SPDX-License-Identifier: GPL-3.0-or-later

//! All help on one page, and the way to tell the makers something. Over a match it is everything
//! one can look up in it: what the buttons of the panel do that was open, the keys as they are set,
//! what the match asks for and plays by, its numbers and its messages. In the menu it is what
//! stands on the page people come from, and the keys. The search goes through all of it, and through
//! the buildings and goods, which have a page of their own (`chains`).

use super::List;
use crate::{
    book,
    chain::{Bit, TALE, Tale, tale},
    menu::{Menu, Over},
    out::Out,
    world::*,
};
use std::rc::Rc;
use wusel_match::{GameId, setup::Tribe};
use wusel_stats::{Changes, Stat, Subject};
use wusel_ui::{
    node::{Sign, id},
    page::*,
    screen::Room,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Shown {
    pub list: List,
    /// Number in [`TABS`].
    pub tab: usize,
    /// Of the keys: keyboard and mouse, controller, fingers.
    pub device: usize,
    /// Which numbers: the place in [`Menu::kinds`].
    pub kind: usize,
    /// What there is without a match ([`World::lookup`]).
    own: Lookup,
}

/// What is chosen first is what most people want who press "?" at a panel.
const TABS: [&str; 5] = ["here", "keys", "match", "numbers", "log"];

/// So many of them are there without a match.
const IN_MENU: usize = 2;

/// What a finger does, and whether Settlers IV knows it, too.
const FINGERS: [(&str, bool); 6] = [("tap", true), ("hold", true), ("drag", true), ("box", true), ("two", true), ("tap-two", false)];

const KINDS: [(Subject, &str); 5] = [
    (Subject::Unit, "help-units"),
    (Subject::Building, "help-buildings"),
    (Subject::Good, "help-goods"),
    (Subject::Spell, "help-spells"),
    (Subject::General, "help-general"),
];

/// Rows of the list are `look:<kind>:<name>`.
const SEEN: &str = "look:seen:";
const HOUSE: &str = "look:house:";
const THING: &str = "look:thing:";
const KEY: &str = "look:key:";
const FINGER: &str = "look:finger:";
const GOAL: &str = "look:goal:";
const RULE: &str = "look:rule:";
const CHANGED: &str = "look:changed:";
const NUMBER: &str = "look:number:";
const TABLE: &str = "look:table:";
const LOG: &str = "look:log:";
const BOOK: &str = "look:book:";

/// The beginning of a text, for one line.
fn short(text: &str) -> &str {
    let line = text.lines().next().unwrap_or_default();
    line.split_once(". ").map_or(line, |l| l.0).trim_end_matches('.')
}

/// About so many letters stand in one line below a name.
const LINE: usize = 52;

/// What stands below this name: a line that is not cut and says more than the name does, or nothing
/// (all of it is said beside the list).
fn brief<'t>(name: &str, text: &'t str) -> &'t str {
    let line = short(text);
    // (Chinese letters are as wide as two)
    let wide: usize = line.chars().map(|c| if c >= '\u{2e80}' { 2 } else { 1 }).sum();
    // "This is the sawmill"
    let longest = name.split_whitespace().max_by_key(|w| w.chars().count()).unwrap_or_default().to_lowercase();
    let again = line.split_whitespace().count() < 6 && !longest.is_empty() && line.to_lowercase().contains(&longest);
    if wide > LINE || again { "" } else { line }
}

/// All numbers of one subject.
fn is_of(s: &Stat, row: &str) -> bool {
    row.split_once(':').is_some_and(|(kind, of)| of == s.of && KINDS.iter().any(|k| k.0 == s.subject && k.1 == kind))
}

impl Menu {
    /// Go to the page. Over a match it is about `World::lookup`, else about the page that is open.
    pub fn open_help(&mut self, ui: &mut Ui) {
        // (back to where they were in it)
        if !self.is_on_way("help") {
            let device = if self.world.can.phone { 2 } else { 0 };
            let own = if self.world.lookup.is_some() { Lookup::default() } else { self.look_here() };
            self.at.help = Shown { device, own, ..Shown::default() };
        }
        self.open(ui, "help");
    }

    /// What this page has that says what it is for.
    fn look_here(&self) -> Lookup {
        let page = self.shown();
        let mut seen: Vec<Sight> = Vec::new();
        let mut add = |name: &str, note: &str| {
            if !name.is_empty() && !note.is_empty() && !seen.iter().any(|s| s.name == name) {
                seen.push(Sight { name: name.into(), note: note.into(), pictured: false });
            }
        };
        for part in &page.parts {
            match &part.body {
                Body::Items(l) => l.items.iter().for_each(|i| add(&i.name, &i.help)),
                Body::Options(all) => all.iter().for_each(|e| add(&e.name, &e.help)),
                Body::Pick(p) => add(&p.name, &p.help),
                _ => {}
            }
        }
        let game = self.book_game().map_or(String::new(), |g| tag(g).into());
        Lookup { game, open: page.title.to_string(), seen, ..Lookup::default() }
    }

    fn looked(&self) -> &Lookup {
        self.world.lookup.as_deref().unwrap_or(&self.at.help.own)
    }

    /// The tribe whose chains the page leads to: the player's own.
    fn help_tribe(&self) -> Option<Tribe> {
        self.world.chains.tribes.first().copied()
    }

    /// A row of the list.
    fn look_row(&self, name: &str, title: &str, note: &str) -> Item {
        Item { note: note.into(), ..Item::new(self.id(name), title) }
    }

    // ---- what there is ----

    fn rows_here(&self, l: &Lookup) -> Vec<Item> {
        let house = l.house.as_ref().and_then(|h| Some((h, self.chain_tale(&format!("house:{h}"))?)));
        let house = house.map(|(h, t)| Item { pic: t.pic, sign: Some(Sign::House), ..self.look_row(&format!("{HOUSE}{h}"), &t.name, &t.note) });
        let seen = l.seen.iter().enumerate().map(|(n, s)| Item {
            pic: s.pictured.then(|| self.pic(Picture::Seen(n))).flatten(),
            ..self.look_row(&format!("{SEEN}{n}"), &s.name, brief(&s.name, &s.note))
        });
        house.into_iter().chain(seen).collect()
    }

    /// The keys of the game that is played: those that all games have first, then its own. In the
    /// menu those of its pages come before them.
    fn help_keys(&self, l: &Lookup) -> Vec<&Control> {
        // (Settlers I has those of II)
        let tag = if l.game == "s1" { "s2" } else { &l.game };
        let of = |c: &&Control| c.id.split_once(':').is_some_and(|i| i.0 == tag);
        let (common, own): (Vec<&Control>, Vec<&Control>) = self.world.controls.iter().filter(of).partition(|c| c.common);
        let of_pages = |c: &&Control| self.world.lookup.is_none() && c.id.starts_with("all:");
        self.world.controls.iter().filter(of_pages).chain(common).chain(own).collect()
    }

    /// Those that have one, as in the options.
    fn key_entries(&self, l: &Lookup, pad: bool) -> Vec<Entry> {
        let mut out = Vec::new();
        let mut head = String::new();
        for c in self.help_keys(l) {
            let chords = if pad { &c.buttons } else { &c.keys };
            if chords.is_empty() {
                continue;
            }
            let title = if c.common { self.t("key-common") } else { self.theirs(&c.group) };
            if title != head {
                out.push(Entry::new(self.id(&format!("head:{title}")), &title, "", Value::Head));
                head = title;
            }
            let value = Value::Keys { chords: chords.clone(), pad: self.world.pad, waiting: None };
            out.push(Entry { changed: c.changed, ..Entry::new(self.id(&format!("key:{}", c.id)), &c.name, "", value) });
        }
        out
    }

    fn rows_of_fingers(&self, l: &Lookup) -> Vec<Item> {
        let known = FINGERS.iter().filter(|f| f.1 || l.game != "s4");
        known.map(|(f, _)| self.look_row(&format!("{FINGER}{f}"), &self.t(&format!("finger-{f}")), &self.t(&format!("finger-{f}-short")))).collect()
    }

    fn rows_of_match(&self, l: &Lookup) -> Vec<Item> {
        let goal = |(n, (title, text)): (usize, &(String, String))| {
            let title = if title.is_empty() { self.t("help-goal") } else { title.clone() };
            Item { sign: Some(Sign::Flag), ..self.look_row(&format!("{GOAL}{n}"), &title, brief(&title, text)) }
        };
        let rule = |(key, value): &(String, i32)| {
            let o = self.world.options.iter().find(|o| o.key == *key)?;
            Some(self.look_row(&format!("{RULE}{key}"), &self.option_name(o), &self.value_name(o, *value)))
        };
        let changed = |(n, c): &(Numbers, Changes)| {
            let lines = self.changed_numbers(n, c).len();
            let name = format!("{} ({})", self.t("help-changed"), badge(&n.tag));
            (lines > 0).then(|| Item { sign: Some(Sign::Star), ..self.look_row(&format!("{CHANGED}{}", n.tag), &name, &lines.to_string()) })
        };
        let goals = l.goal.iter().enumerate().map(goal);
        goals.chain(l.numbers.iter().filter_map(changed)).chain(l.rules.iter().filter_map(rule)).collect()
    }

    /// The kinds of numbers the games of the match have.
    fn kinds(&self, l: &Lookup) -> Vec<(Subject, &'static str)> {
        KINDS.into_iter().filter(|k| l.numbers.iter().any(|(n, _)| n.stats.iter().any(|s| s.subject == k.0))).collect()
    }

    /// `None`: all kinds.
    fn rows_of_numbers(&self, l: &Lookup, kind: Option<Subject>) -> Vec<Item> {
        let tables = l.tables.iter().enumerate().map(|(n, t)| Item { sign: Some(Sign::Star), ..self.look_row(&format!("{TABLE}{n}"), &t.title, "") });
        let mut out: Vec<Item> = tables.filter(|_| kind.is_none_or(|k| k == Subject::Unit)).collect();
        for (n, _) in &l.numbers {
            let mut last = None;
            let mut known = std::collections::HashSet::new();
            for s in n.stats.iter().filter(|s| kind.is_none_or(|k| k == s.subject)) {
                if last == Some((s.subject, &s.of)) || !known.insert((KINDS.iter().position(|k| k.0 == s.subject), &s.of)) {
                    continue;
                }
                last = Some((s.subject, &s.of));
                let kind = KINDS.iter().find(|k| k.0 == s.subject).map_or("", |k| k.1);
                let name = if s.subject == Subject::General { self.t("help-general") } else { self.subject_name(n, s) };
                let tribe = self.world.chains.tribes.iter().find(|t| tag(t.game) == n.tag).map(|t| t.number);
                out.push(Item {
                    pic: self.pic(Picture::Subject(n.tag.clone(), tribe, s.subject, s.of.clone())),
                    badge: if l.numbers.len() > 1 { badge(&n.tag).into() } else { "".into() },
                    ..self.look_row(&format!("{NUMBER}{}:{kind}:{}", n.tag, s.of), &name, "")
                });
            }
        }
        out
    }

    /// The newest first.
    fn rows_of_log(&self, l: &Lookup) -> Vec<Item> {
        let row = |(n, (at, text)): (usize, &(Option<u32>, String))| self.look_row(&format!("{LOG}{n}"), short(text), &at.map_or(String::new(), |s| clock(s.into())));
        l.log.iter().enumerate().rev().map(row).collect()
    }

    /// All that these words are about.
    fn look_for(&self, l: &Lookup, text: &str) -> Vec<Item> {
        let mut out = self.rows_here(l);
        out.retain(|i| match self.name_of(i.id).strip_prefix(SEEN).and_then(|n| l.seen.get(n.parse::<usize>().ok()?)) {
            Some(s) => Menu::fits(text, &[&s.name, &s.note]),
            None => Menu::fits(text, &[&i.name, &i.note]),
        });
        for c in self.help_keys(l).into_iter().filter(|c| Menu::fits(text, &[&c.name, &c.words[0], &c.words[1]])) {
            let words = Menu::line(&[&c.words[0], &c.words[1]]);
            out.push(Item { sign: Some(Sign::Keyboard), ..self.look_row(&format!("{KEY}{}", c.id), &c.name, &words) });
        }
        // (a button that builds it tells all about a house, too)
        let known: Vec<String> = out.iter().filter_map(|i| self.look_chain(l, &self.name_of(i.id))).collect();
        for (of, name, pic) in self.chain_hits(text) {
            if known.iter().any(|k| **k == *of) {
                continue;
            }
            let row = match of.strip_prefix("house:") {
                Some(h) => Item { pic, sign: Some(Sign::House), ..self.look_row(&format!("{HOUSE}{h}"), &name, "") },
                None => Item { pic, ..self.look_row(&format!("look:{of}"), &name, "") },
            };
            out.push(row);
        }
        let chapters = self.chapter_hits(&l.game, text).into_iter();
        out.extend(chapters.map(|(c, w)| Item { id: self.id(&format!("{BOOK}{}", c.id)), ..self.book_row(c, w) }));
        let fields = |row: &str| {
            let (game, of) = row.strip_prefix(NUMBER)?.split_once(':')?;
            let (n, _) = l.numbers.iter().find(|n| n.0.tag == game)?;
            Some(n.stats.iter().filter(|s| is_of(s, of)).any(|s| Menu::fits(text, &[&self.subject_name(n, s), &self.field_name(n, s)])))
        };
        let numbers = self.rows_of_numbers(l, None).into_iter();
        out.extend(numbers.filter(|i| Menu::fits(text, &[&i.name]) || fields(&self.name_of(i.id)).unwrap_or(false)));
        let of_match = self.rows_of_match(l).into_iter().filter(|i| {
            let about = self.look_text(l, &self.name_of(i.id));
            Menu::fits(text, &[&i.name, &i.note, &about])
        });
        out.extend(of_match);
        out.extend(self.rows_of_fingers(l).into_iter().filter(|i| Menu::fits(text, &[&i.name, &i.note])));
        out.extend(self.rows_of_log(l).into_iter().filter(|i| Menu::fits(text, &[&i.name])));
        out
    }

    // ---- all about one row ----

    /// The words of a goal or a rule.
    fn look_text(&self, l: &Lookup, row: &str) -> String {
        if let Some(g) = row.strip_prefix(GOAL).and_then(|n| l.goal.get(n.parse::<usize>().ok()?)) {
            return g.1.clone();
        }
        let of = |key: &str| self.world.options.iter().find(|o| o.key == key);
        let value = |o: &Opt| l.rules.iter().find(|r| r.0 == o.key).map_or(0, |r| r.1);
        row.strip_prefix(RULE).and_then(of).map_or(String::new(), |o| self.option_help(o, value(o)))
    }

    /// The same number of all tribes in one line: its name and what it is.
    fn number_line(&self, n: &Numbers, c: &Changes, all: &[&Stat]) -> (String, String) {
        let own: Vec<&Stat> = all.iter().copied().filter(|s| s.tribe.is_none_or(|t| n.tribes.contains(&t))).collect();
        let all = if own.is_empty() { all.to_vec() } else { own };
        let text = |s: &Stat| {
            let (now, usual) = (self.number_text(s, c.value(s)), self.number_text(s, s.original));
            if now == usual { now } else { format!("{now} ({})", self.tw("help-original", &[("value", &usual)])) }
        };
        let first = text(all[0]);
        let value = match all.iter().all(|s| text(s) == first) {
            true => first,
            false => all.iter().map(|s| format!("{}: {}", s.tribe.map_or(String::new(), |t| self.name_in(n, t)), text(s))).collect::<Vec<_>>().join(" · "),
        };
        (self.field_name(n, all[0]), value)
    }

    /// Those that are together in one line.
    fn together<'a>(stats: impl Iterator<Item = &'a Stat>) -> Vec<Vec<&'a Stat>> {
        let mut out: Vec<Vec<&Stat>> = Vec::new();
        for s in stats {
            match out.iter_mut().find(|l| l[0].name == s.name) {
                Some(l) => l.push(s),
                None => out.push(vec![s]),
            }
        }
        out
    }

    /// What this match has other numbers for.
    fn changed_numbers(&self, n: &Numbers, c: &Changes) -> Vec<(String, String)> {
        let other = n.stats.iter().filter(|s| c.value(s) != s.original && s.tribe.is_none_or(|t| n.tribes.contains(&t)));
        let line = |all: &Vec<&Stat>| {
            let (field, value) = self.number_line(n, c, all);
            (if all[0].subject == Subject::General { field } else { format!("{}: {field}", self.subject_name(n, all[0])) }, value)
        };
        Menu::together(other).iter().map(line).collect()
    }

    fn look_tale(&self, l: &Lookup, row: &str) -> Tale {
        let of = |kind: &str| row.strip_prefix(kind);
        let words = |name: &str, text: &str| {
            let bits = if text.trim().is_empty() { Vec::new() } else { vec![Bit::Text(text.into())] };
            Tale { name: name.into(), bits, ..Tale::default() }
        };
        let pairs = |all: Vec<(String, String)>| all.into_iter().map(|(name, value)| Bit::Pair(name.into(), value.into()));
        if let Some((n, s)) = of(SEEN).and_then(|n| n.parse::<usize>().ok()).and_then(|n| Some((n, l.seen.get(n)?))) {
            let pic = s.pictured.then(|| self.pic(Picture::Seen(n))).flatten();
            let mut t = Tale { pic, ..words(&s.name, &s.note) };
            // it builds a house: what that is good for, too
            if let Some(house) = self.look_chain(l, row).and_then(|h| self.chain_tale(&h)) {
                let told = !t.bits.is_empty();
                t.bits.extend(house.bits.into_iter().filter(|b| !(told && matches!(b, Bit::Text(_)))));
            }
            return t;
        }
        if let Some(chain) = self.look_chain(l, row) {
            return self.chain_tale(&chain).unwrap_or_default();
        }
        if let Some(chapter) = of(BOOK) {
            return self.chapter_tale(chapter).unwrap_or_default();
        }
        if let Some(c) = of(KEY).and_then(|k| self.world.controls.iter().find(|c| c.id == k)) {
            let keys = [("keyboard", &c.words[0]), ("controller", &c.words[1])];
            let bits = pairs(keys.iter().filter(|k| !k.1.is_empty()).map(|(name, k)| (self.t(name), k.to_string())).collect());
            return Tale { sign: Some(Sign::Keyboard), name: c.name.as_str().into(), bits: bits.collect(), ..Tale::default() };
        }
        if let Some(f) = of(FINGER) {
            return Tale { sign: Some(Sign::Touch), ..words(&self.t(&format!("finger-{f}")), &self.t(&format!("finger-{f}-help"))) };
        }
        if let Some(n) = of(GOAL).and_then(|n| n.parse::<usize>().ok()) {
            let (title, text) = l.goal.get(n).cloned().unwrap_or_default();
            return words(&if title.is_empty() { self.t("help-goal") } else { title }, &text);
        }
        if let Some((key, value)) = of(RULE).and_then(|k| l.rules.iter().find(|r| r.0 == k)) {
            let Some(o) = self.world.options.iter().find(|o| o.key == *key) else { return Tale::default() };
            let mut t = words(&self.option_name(o), &self.option_help(o, *value));
            let usual = o.presets.map(|p| (self.t("original"), self.value_name(o, p[0])));
            t.bits.extend(pairs([(self.t("help-now"), self.value_name(o, *value))].into_iter().chain(usual).collect()));
            return t;
        }
        if let Some((n, c)) = of(CHANGED).and_then(|g| l.numbers.iter().find(|n| n.0.tag == g)) {
            return Tale { name: self.t("help-changed").into(), bits: pairs(self.changed_numbers(n, c)).collect(), ..Tale::default() };
        }
        if let Some((game, of)) = of(NUMBER).and_then(|r| r.split_once(':'))
            && let Some((n, c)) = l.numbers.iter().find(|n| n.0.tag == game)
        {
            let all = Menu::together(n.stats.iter().filter(|s| is_of(s, of)));
            let Some(s) = all.first().map(|a| a[0]) else { return Tale::default() };
            let tribe = self.world.chains.tribes.iter().find(|t| tag(t.game) == n.tag).map(|t| t.number);
            return Tale {
                pic: self.pic(Picture::Subject(n.tag.clone(), tribe, s.subject, s.of.clone())),
                name: if s.subject == Subject::General { self.t("help-general") } else { self.subject_name(n, s) }.into(),
                bits: pairs(all.iter().map(|a| self.number_line(n, c, a)).collect()).collect(),
                ..Tale::default()
            };
        }
        if let Some(t) = of(TABLE).and_then(|n| l.tables.get(n.parse::<usize>().ok()?)) {
            let text = Bit::Text(t.text.as_str().into());
            return Tale { name: t.title.as_str().into(), bits: std::iter::once(text).chain(pairs(t.lines.clone())).collect(), ..Tale::default() };
        }
        if let Some((at, text)) = of(LOG).and_then(|n| l.log.get(n.parse::<usize>().ok()?)) {
            // (one sentence is all there is to say)
            let name = short(text);
            let more = if text.trim().trim_end_matches('.') == name { "" } else { text };
            return Tale { note: at.map_or(String::new(), |s| clock(s.into())).into(), ..words(name, more) };
        }
        Tale::default()
    }

    /// The house or good of the chains that a row is about.
    fn look_chain(&self, l: &Lookup, row: &str) -> Option<String> {
        match row.strip_prefix(SEEN) {
            Some(n) => self.house_called(&l.seen.get(n.parse::<usize>().ok()?)?.name),
            None => (row.starts_with(HOUSE) || row.starts_with(THING)).then(|| row["look:".len()..].into()),
        }
    }

    /// Where a row leads to: the button's name, its text and its sign.
    fn look_leads(&self, l: &Lookup, row: &str) -> Option<(&'static str, &'static str, Sign)> {
        if self.look_chain(l, row).is_some() {
            Some(("to-chains", "chains", Sign::House))
        } else if row.starts_with(BOOK) {
            Some(("to-book", "book", Sign::Right))
        } else if row.starts_with(KEY) {
            Some(("to-controls", "controls", Sign::Keyboard))
        } else if row.starts_with(RULE) {
            Some(("to-options", "options", Sign::Gear))
        } else {
            None
        }
    }

    // ---- the page ----

    pub(crate) fn help_page(&self) -> Page {
        let shown = &self.at.help;
        let mut p = Page::new("help", "help", &self.t("help"));
        let l = self.looked();
        let tabs = &TABS[..if self.world.lookup.is_some() { TABS.len() } else { IN_MENU }];
        p = p.note(&l.open);
        let text = shown.list.text.trim();
        let at = tabs[shown.tab.min(tabs.len() - 1)];
        let finding = !text.is_empty();
        let mut at_chains = false;
        // where the row leads to; and the way to the makers, on every side of the page
        let mut act = Vec::new();
        let kinds = self.kinds(l);
        let kind = shown.kind.min(kinds.len().saturating_sub(1));
        if at == "keys" && !finding && shown.device < 2 {
            let entries = self.key_entries(l, shown.device == 1);
            p = match entries.is_empty() {
                true => p.with("story", self.empty("controls-none", "controls-none-text")),
                false => p.with("main", Body::Options(entries.into())),
            };
        } else {
            let items = self.kept("look-list", &shown.list, || match at {
                _ if finding => self.look_for(l, text),
                "here" => self.rows_here(l),
                "keys" => self.rows_of_fingers(l),
                "match" => self.rows_of_match(l),
                "numbers" => self.rows_of_numbers(l, kinds.get(kind).map(|k| k.0)),
                _ => self.rows_of_log(l),
            });
            match self.seen_row(&items, &shown.list) {
                None if finding => p = p.with("story", self.empty("no-hits", "no-hits-text")),
                None => p = p.with("story", self.empty("help-nothing", &format!("help-nothing-{at}"))),
                Some(row) => {
                    let about = self.look_tale(l, &row);
                    let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
                    p = p.with("list", Body::Items(items)).with("story", Body::Own(Rc::new(move |room: &Room| tale(&about, room)))).first(first);
                    if let Some((name, key, sign)) = self.look_leads(l, &row) {
                        at_chains = name == "to-chains";
                        act.push(self.main(name, key, Some(sign)));
                    }
                }
            }
        }
        if !finding {
            let names = tabs.iter().map(|t| self.t(&format!("help-{t}"))).collect();
            p = p.with("tabs", Body::Pick(Pick { tabs: true, ..self.pick("part", "", names, shown.tab) }));
            if at == "keys" {
                let names = ["keyboard", "controller", "fingers"].iter().map(|n| self.t(n)).collect();
                p = p.with("device", Body::Pick(self.pick("device", "", names, shown.device)));
            }
            if at == "numbers" && kinds.len() > 1 {
                let names = kinds.iter().map(|k| self.t(k.1)).collect();
                p = p.with("category", Body::Pick(self.pick("category", "", names, kind))).opening("category");
            }
        }
        // where one goes on from here
        // (a building leads there itself: not two buttons with one name)
        let has_chains = if self.world.lookup.is_some() { self.help_tribe().is_some() } else { !self.world.have().is_empty() };
        let chains = (has_chains && !at_chains).then(|| self.small("chains", "chains", None));
        let chains = chains.into_iter().chain(self.has_book().then(|| self.small("book", "book", None)));
        act.push(self.button("report", "report", Some(Sign::Flag), Rank::Normal));
        p = p.with("act", Body::Items(Items::new("help-act", act)));
        let more: Vec<Item> = match at {
            _ if finding => Vec::new(),
            "here" => chains.chain(l.manual.then(|| self.small("manual", "manual", None))).chain([self.small("credits", "credits", None)]).collect(),
            "keys" => vec![self.small("controls", "help-set-keys", None)],
            "match" => vec![self.small("options", "help-set-options", None)],
            "numbers" => chains.collect(),
            _ => Vec::new(),
        };
        if !more.is_empty() {
            p = p.with("more", Body::Items(Items::new("help-more", more)));
        }
        p.with("search", self.search("search", &shown.list.text, "search"))
    }

    /// What is shown is a chapter of the book.
    fn at_chapter(&self) -> bool {
        let items = self.lists.borrow().get("look-list").cloned();
        items.and_then(|items| self.seen_row(&items, &self.at.help.list)).is_some_and(|r| r.starts_with(BOOK))
    }

    /// Where this row leads to.
    fn follow_row(&mut self, ui: &mut Ui, seat: usize, row: &str) {
        if let Some(key) = row.strip_prefix(KEY) {
            self.to_controls(ui, seat, key);
        } else if let Some(key) = row.strip_prefix(RULE) {
            self.at.options.text = self.world.options.iter().find(|o| o.key == key).map_or(String::new(), |o| self.option_name(o));
            self.open(ui, "options");
        } else if let Some(chapter) = row.strip_prefix(BOOK) {
            self.open_book(ui, Some(chapter));
        } else if let Some(chain) = self.look_chain(self.looked(), row) {
            self.to_chains(ui, &chain);
        }
    }

    /// The chapter about the building that is shown or was open in the match.
    fn chapter_here(&self) -> Option<&'static str> {
        let l = self.world.lookup.as_deref()?;
        let row = self.lists.borrow().get("look-list").cloned().and_then(|items| self.seen_row(&items, &self.at.help.list));
        let shown = row.and_then(|r| Some(self.look_chain(l, &r)?.strip_prefix("house:")?.to_owned()));
        let about = |house: &String| book::about(&l.game, house).map(|c| c.id);
        shown.as_ref().and_then(about).or_else(|| l.house.as_ref().and_then(about))
    }

    fn to_controls(&mut self, ui: &mut Ui, seat: usize, key: &str) {
        let Some(c) = self.world.controls.iter().find(|c| c.id == key) else { return };
        let group = self.control_groups().iter().position(|g| *g == c.group).unwrap_or(0);
        self.at.controls = super::options::Controls { group, pad: self.at.help.device == 1, ..Default::default() };
        let line = id(&format!("key:{key}"));
        self.open(ui, "controls");
        ui.focus(seat, line, 0);
    }

    pub(crate) fn on_help(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let clear = |s: &mut Shown| s.list = List::default();
        match (&e.what, name) {
            (What::Choose(n), "part") => {
                self.at.help.tab = *n;
                clear(&mut self.at.help);
            }
            (What::Choose(n), "device") => {
                self.at.help.device = *n;
                clear(&mut self.at.help);
            }
            (What::Choose(n), "category") => {
                self.at.help.kind = *n;
                clear(&mut self.at.help);
            }
            (What::Press, "category") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Text(t), "search") => {
                clear(&mut self.at.help);
                self.at.help.list.text = t.clone();
            }
            // (what they have begun to write there stays)
            (What::Press, "report") if self.is_on_way("report") => self.open(ui, "report"),
            (What::Press, "report") => self.out(Out::AskReport),
            (What::Press, "manual") => self.out(Out::Manual(self.world.over.unwrap_or(GameId::S4))),
            (What::Press, _) if name.starts_with("look:") => {
                let l = &mut self.at.help.list;
                let again = l.chosen == name;
                (l.chosen, l.seen) = (name.into(), String::new());
                if ui.rect(TALE).is_none() {
                    self.over(ui, None, Place::Center, Over::Behind("story".into()));
                } else if again {
                    self.follow_row(ui, e.seat, name);
                }
            }
            (What::Press, "to-chains" | "to-book" | "to-controls" | "to-options") => {
                let items = self.lists.borrow().get("look-list").cloned();
                let row = items.and_then(|items| self.seen_row(&items, &self.at.help.list));
                if let Some(row) = row {
                    self.follow_row(ui, e.seat, &row);
                }
            }
            (What::Press, _) if name.starts_with("key:") => self.to_controls(ui, e.seat, &name[4..]),
            (What::Press, "book") => {
                let chapter = self.chapter_here();
                self.open_book(ui, chapter);
            }
            // (the text of a chapter leads on in the book)
            (What::Press, _) if name.starts_with("go:") => match self.at_chapter() {
                true => self.follow_book(ui, e, &name[3..]),
                false => self.to_chains(ui, &name[3..]),
            },
            (What::Press, "chains") => {
                let tribe = self.help_tribe();
                self.open_chains(ui, tribe, None);
            }
            _ => _ = self.follow(ui, e, name),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_stats::Unit;

    #[test]
    fn beginnings() {
        assert_eq!(short("Tears it down. The goods stay."), "Tears it down");
        assert_eq!(short("One line\nand another"), "One line");
        assert_eq!(short(""), "");
        // a line of its own only if it has room there
        assert_eq!(brief("Demolish", "Tears it down. The goods stay."), "Tears it down");
        assert_eq!(brief("Settlers", "How many there are of each profession, and what they are to become."), "");
        assert_eq!(brief("", "一二三四五六七八九十一二三四五六七八九十一二三四五六七"), "");
        // and if it says more than the name
        assert_eq!(brief("Small house", "This is the small house."), "");
        assert_eq!(brief("Priority", "Building material comes here first."), "Building material comes here first");
    }

    #[test]
    fn which_numbers_belong_to_a_row() {
        let s = Stat {
            name: "miller.health".into(),
            old: &[],
            subject: Subject::Unit,
            of: "MILLER".into(),
            field: "health".into(),
            tribe: None,
            unit: Unit::Points,
            original: 1,
            min: 0,
            max: 2,
        };
        assert!(is_of(&s, "help-units:MILLER"));
        assert!(!is_of(&s, "help-buildings:MILLER") && !is_of(&s, "help-units:MILL"));
    }
}
