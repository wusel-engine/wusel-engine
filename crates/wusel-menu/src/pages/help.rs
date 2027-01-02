// SPDX-License-Identifier: GPL-3.0-or-later

//! All help on one page, and the way to tell the makers something: that button is the largest and
//! has the same place on every side of it. How the game works comes first (over a match what it asks
//! for before that, and what it plays by after it), then the keys as they are set, and what the
//! buttons on the screen do. The search goes through all of it, through the buildings and goods,
//! which have a page of their own (`chains`), and through the numbers of a match.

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
    /// What there is without a match ([`World::lookup`]).
    own: Lookup,
}

/// The sides of the page, as few as can be.
const TABS: [&str; 3] = ["how", "keys", "here"];

/// What a finger does.
const FINGERS: [&str; 8] = ["tap", "hold", "drag", "box", "two", "turn", "tilt", "tap-two"];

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
const RULES: &str = "look:rules";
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
            self.at.help.tab = self.first_with_help();
        }
        self.open(ui, "help");
    }

    /// The first side of the page that has something to say.
    fn first_with_help(&self) -> usize {
        let (l, device) = (self.looked(), self.at.help.device);
        let has = |at: &&str| match **at {
            "how" => !self.rows_how(l).is_empty(),
            "keys" => device == 2 || !self.key_entries(l, device == 1).is_empty(),
            _ => !self.rows_here(l).is_empty(),
        };
        TABS.iter().position(|t| has(t)).unwrap_or(0)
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

    /// The building whose window was open.
    fn row_of_house(&self, l: &Lookup) -> Option<Item> {
        let h = l.house.as_ref()?;
        let t = self.chain_tale(&format!("house:{h}"))?;
        Some(Item { pic: t.pic, sign: Some(Sign::House), ..self.look_row(&format!("{HOUSE}{h}"), &t.name, &t.note) })
    }

    /// How it works: what is asked for (a goal that every match has comes after the chapters), what
    /// was open, the chapters about the game, and what is not as in the original.
    fn rows_how(&self, l: &Lookup) -> Vec<Item> {
        // (the one about the building that was open is what they want to know)
        let near = l.house.as_ref().and_then(|h| book::about(&l.game, h)).map(|c| c.id);
        let (near, others): (Vec<_>, Vec<_>) = self.chapter_hits(&l.game, "").into_iter().partition(|(c, _)| Some(c.id) == near);
        let chapters = near.into_iter().chain(others).map(|(c, w)| Item { id: self.id(&format!("{BOOK}{}", c.id)), ..self.book_row(c, w) });
        let rules = (!l.rules.is_empty()).then(|| Item { sign: Some(Sign::Gear), ..self.look_row(RULES, &self.t("help-rules"), &l.rules.len().to_string()) });
        let (first, last) = if l.own_goal { (self.rows_of_goals(l), Vec::new()) } else { (Vec::new(), self.rows_of_goals(l)) };
        first.into_iter().chain(self.row_of_house(l)).chain(chapters).chain(last).chain(rules).chain(self.rows_of_changes(l)).collect()
    }

    /// Whether there is more to tell of it than its name.
    fn tells(&self, s: &Sight) -> bool {
        !s.note.trim().is_empty() || self.house_called(&s.name).is_some()
    }

    /// First what they pointed at, else the building that was open, and then all that is seen: what
    /// has only a name comes last.
    fn rows_here(&self, l: &Lookup) -> Vec<Item> {
        let house = self.row_of_house(l);
        let mut all: Vec<(usize, &Sight)> = l.seen.iter().enumerate().collect();
        all.sort_by_key(|(n, s)| !(l.pointed && *n == 0 || self.tells(s)));
        let seen = all.into_iter().map(|(n, s)| Item {
            pic: s.pictured.then(|| self.pic(Picture::Seen(n))).flatten(),
            ..self.look_row(&format!("{SEEN}{n}"), &s.name, brief(&s.name, &s.note))
        });
        let mut out: Vec<Item> = seen.collect();
        if let Some(house) = house {
            out.insert(usize::from(l.pointed).min(out.len()), house);
        }
        out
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
        let known = FINGERS.iter().filter(|f| match **f {
            "tap-two" => l.game != "s4",
            // (where there is a view in 3D)
            "turn" | "tilt" => matches!(l.game.as_str(), "s1" | "s2"),
            _ => true,
        });
        known.map(|f| self.look_row(&format!("{FINGER}{f}"), &self.t(&format!("finger-{f}")), &self.t(&format!("finger-{f}-short")))).collect()
    }

    /// What a goal is called: by its own name, but not by that of the map. (Where the map only tells
    /// of itself, and the match has another rule, that one is the goal.)
    fn goal_name(&self, l: &Lookup, title: &str) -> String {
        match title {
            "" => self.t("help-goal"),
            t if t == l.map && l.goal.iter().any(|g| g.0 != t) => self.t("help-about"),
            t if t == l.map => self.t("help-goal"),
            t => t.into(),
        }
    }

    fn rows_of_goals(&self, l: &Lookup) -> Vec<Item> {
        let goal = |(n, (title, text)): (usize, &(String, String))| {
            let name = self.goal_name(l, title);
            let of_map = title.is_empty() || *title == l.map;
            let note = if of_map && !l.map.is_empty() { &*l.map } else { brief(&name, text) };
            Item { sign: Some(Sign::Flag), ..self.look_row(&format!("{GOAL}{n}"), &name, note) }
        };
        l.goal.iter().enumerate().map(goal).collect()
    }

    fn rows_of_rules(&self, l: &Lookup) -> Vec<Item> {
        let rule = |(key, value): &(String, i32)| {
            let o = self.world.options.iter().find(|o| o.key == *key)?;
            Some(self.look_row(&format!("{RULE}{key}"), &self.option_name(o), &self.value_name(o, *value)))
        };
        l.rules.iter().filter_map(rule).collect()
    }

    /// Of every game with other numbers than its own.
    fn rows_of_changes(&self, l: &Lookup) -> Vec<Item> {
        let changed = |(n, c): &(Numbers, Changes)| {
            let lines = self.changed_numbers(n, c).len();
            let name = format!("{} ({})", self.t("help-changed"), badge(&n.tag));
            (lines > 0).then(|| Item { sign: Some(Sign::Star), ..self.look_row(&format!("{CHANGED}{}", n.tag), &name, &lines.to_string()) })
        };
        l.numbers.iter().filter_map(changed).collect()
    }

    /// (These are only found: nobody reads through all of them.)
    fn rows_of_numbers(&self, l: &Lookup) -> Vec<Item> {
        let tables = l.tables.iter().enumerate().map(|(n, t)| Item { sign: Some(Sign::Star), ..self.look_row(&format!("{TABLE}{n}"), &t.title, "") });
        let mut out: Vec<Item> = tables.collect();
        for (n, _) in &l.numbers {
            let mut last = None;
            let mut known = std::collections::HashSet::new();
            for s in n.stats.iter() {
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
        let numbers = self.rows_of_numbers(l).into_iter();
        out.extend(numbers.filter(|i| Menu::fits(text, &[&i.name]) || fields(&self.name_of(i.id)).unwrap_or(false)));
        let of_match = self.rows_of_goals(l).into_iter().chain(self.rows_of_changes(l)).chain(self.rows_of_rules(l)).filter(|i| {
            let about = self.look_text(l, &self.name_of(i.id));
            Menu::fits(text, &[&i.name, &i.note, &about])
        });
        out.extend(of_match);
        out.extend(self.rows_of_fingers(l).into_iter().filter(|i| Menu::fits(text, &[&i.name, &i.note])));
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
                // (its first text says what the note has said already)
                let again = !t.bits.is_empty() && matches!(house.bits.first(), Some(Bit::Text(_)));
                t.bits.extend(house.bits.into_iter().skip(again as usize));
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
            return words(&self.goal_name(l, &title), &text);
        }
        if let Some((key, value)) = of(RULE).and_then(|k| l.rules.iter().find(|r| r.0 == k)) {
            let Some(o) = self.world.options.iter().find(|o| o.key == *key) else { return Tale::default() };
            let mut t = words(&self.option_name(o), &self.option_help(o, *value));
            let usual = o.presets.map(|p| (self.t("original"), self.value_name(o, p[0])));
            t.bits.extend(pairs([(self.t("help-now"), self.value_name(o, *value))].into_iter().chain(usual).collect()));
            return t;
        }
        if row == RULES {
            let all = self.rows_of_rules(l).into_iter().map(|i| (i.name.to_string(), i.note.to_string())).collect();
            return Tale { sign: Some(Sign::Gear), name: self.t("help-rules").into(), bits: pairs(all).collect(), ..Tale::default() };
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
        } else if row.starts_with(RULE) || row == RULES {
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
        p = p.note(&l.open);
        let text = shown.list.text.trim();
        let at = TABS[shown.tab.min(TABS.len() - 1)];
        let finding = !text.is_empty();
        let mut at_chains = false;
        // where the row leads to
        let mut act = Vec::new();
        if at == "keys" && !finding && shown.device < 2 {
            let entries = self.key_entries(l, shown.device == 1);
            p = match entries.is_empty() {
                true => p.with("story", self.empty("controls-none", "controls-none-text")),
                false => p.with("main", Body::Options(entries.into())),
            };
        } else {
            let items = self.kept("look-list", &shown.list, || match at {
                _ if finding => self.look_for(l, text),
                "how" => self.rows_how(l),
                "keys" => self.rows_of_fingers(l),
                _ => self.rows_here(l),
            });
            match self.seen_row(&items, &shown.list) {
                None if finding => p = p.with("story", self.empty("no-hits", "no-hits-text")),
                None => p = p.with("story", self.empty("help-nothing", &format!("help-nothing-{at}"))),
                Some(row) => {
                    let about = self.look_tale(l, &row);
                    let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
                    // (half a window with nothing in it only looks as if something was missing)
                    let names = at == "here" && !finding && l.house.is_none() && !l.seen.iter().any(|s| self.tells(s));
                    p = p.with("list", Body::Items(items)).first(first);
                    if !names {
                        p = p.with("story", Body::Own(Rc::new(move |room: &Room| tale(&about, room))));
                    }
                    if let Some((name, key, sign)) = self.look_leads(l, &row) {
                        at_chains = name == "to-chains";
                        act.push(self.button(name, key, Some(sign), Rank::Normal));
                    }
                }
            }
        }
        if !finding {
            let names = TABS.iter().map(|t| self.t(&format!("help-{t}"))).collect();
            p = p.with("tabs", Body::Pick(Pick { tabs: true, ..self.pick("part", "", names, shown.tab) }));
            if at == "keys" {
                let names = ["keyboard", "controller", "fingers"].iter().map(|n| self.t(n)).collect();
                p = p.with("device", Body::Pick(self.pick("device", "", names, shown.device)));
            }
        }
        // the way to the makers, on every side of the page
        // (a controller has a button for it, which is shown beside it)
        let key = if self.world.can.phone || self.with_pad { String::new() } else { self.t("help-report-key") };
        let main = self.main("report", "help-report", Some(Sign::Flag));
        // (one key is enough: where F2 is said, the menu's own for it is not shown beside it)
        let report = Item { key: main.key.filter(|_| key.is_empty()), note: key.into(), ..main };
        p = p.with("report", Body::Items(Items::new("help-report", vec![report])));
        if !act.is_empty() {
            p = p.with("act", Body::Items(Items::new("help-act", act)));
        }
        // where one goes on from here
        // (a building leads there itself: not two buttons with one name)
        let has_chains = if self.world.lookup.is_some() { self.help_tribe().is_some() } else { !self.world.have().is_empty() };
        let more: Vec<Item> = match at {
            _ if finding => Vec::new(),
            "how" => {
                let chains = (has_chains && !at_chains).then(|| self.small("chains", "chains", Some(Sign::Leads)));
                let manual = l.manual.then(|| self.small("manual", "manual", None));
                chains.into_iter().chain(manual).chain([self.small("credits", "credits", Some(Sign::Heart))]).collect()
            }
            "keys" => vec![self.small("controls", "help-set-keys", Some(Sign::Keyboard))],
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
        } else if row == RULES {
            self.open(ui, "options");
        } else if let Some(key) = row.strip_prefix(RULE) {
            self.at.options.text = self.world.options.iter().find(|o| o.key == key).map_or(String::new(), |o| self.option_name(o));
            self.open(ui, "options");
        } else if let Some(chapter) = row.strip_prefix(BOOK) {
            self.open_book(ui, Some(chapter));
        } else if let Some(chain) = self.look_chain(self.looked(), row) {
            self.to_chains(ui, &chain);
        }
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
