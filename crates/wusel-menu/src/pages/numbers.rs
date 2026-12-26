// SPDX-License-Identifier: GPL-3.0-or-later

//! Every number of every building and unit, to change. What is changed belongs
//! to the preset.

use super::List;
use crate::{
    menu::{Menu, Over, Question, Then},
    world::*,
};
use std::collections::BTreeSet;
use wusel_input::action::Action;
use wusel_options::balances::{self, KEY, own_changes};
use wusel_stats::{Changes, Stat, Subject, Unit};
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Shown {
    pub list: List,
    /// 0: all tribes, else the number in `Numbers::tribes` plus 1.
    pub tribe: usize,
    pub only_changed: bool,
}

/// `BUILDING_WOODCUTTERHUT` → `Woodcutterhut`: better than nothing.
pub(super) fn readable(of: &str) -> String {
    let rest = ["BUILDING_", "SETTLER_", "VEHICLE_", "GOOD_", "SPELL_"].iter().find_map(|p| of.strip_prefix(p)).unwrap_or(of);
    let mut out = rest.replace(['_', '.', '-'], " ").to_lowercase();
    if let Some(c) = out.get_mut(0..1) {
        c.make_ascii_uppercase();
    }
    out
}

fn kind(s: Subject) -> &'static str {
    match s {
        Subject::Building => "building",
        Subject::Unit => "unit",
        Subject::Good => "good",
        Subject::Spell => "spell",
        Subject::General => "general",
    }
}

/// 1, 2, 5, 10, 20 … so that the way from one end to the other has at most
/// about 200 steps.
fn step(from: i32, to: i32) -> i32 {
    let way = (i64::from(to) - i64::from(from)).max(1) / 200;
    let steps = (0..9).flat_map(|k| [1, 2, 5].map(|f| f * 10i64.pow(k)));
    steps.into_iter().find(|s| *s >= way).unwrap_or(1_000_000_000) as i32
}

/// What a number is worth in what people read, and the word behind it.
fn shown(unit: Unit) -> (f32, &'static str) {
    match unit {
        Unit::Milliseconds => (1000.0, " s"),
        Unit::Percent => (1.0, " %"),
        _ => (1.0, " "),
    }
}

/// One line: the same number of one tribe, or of all of them.
struct Line<'a> {
    stats: Vec<&'a Stat>,
    all: bool,
}

impl Line<'_> {
    fn value(&self, c: &Changes) -> i32 {
        c.value(self.stats[0])
    }

    fn changed(&self, c: &Changes) -> bool {
        self.stats.iter().any(|s| c.value(s) != s.original)
    }

    /// The tribes do not have the same.
    fn mixed(&self, c: &Changes) -> bool {
        self.stats.iter().any(|s| c.value(s) != self.value(c))
    }

    /// `None`: as the game has it.
    fn set(&self, c: &mut Changes, value: Option<i32>) {
        if !self.all {
            return c.set(self.stats[0], value.unwrap_or(self.stats[0].original));
        }
        for s in &self.stats {
            for name in std::iter::once(s.name.as_str()).chain(s.old.iter().copied()) {
                c.0.remove(name);
                if let Some(t) = s.tribe {
                    c.0.remove(&format!("{t}/{name}"));
                }
            }
        }
        // one entry for all tribes
        if let Some(v) = value.filter(|v| self.stats.iter().any(|s| s.original != *v)) {
            c.0.insert(self.stats[0].name.clone(), v);
        }
    }
}

impl Menu {
    /// The usual numbers are those of the options in use.
    pub(crate) fn choose_bases(&mut self) {
        let mut numbers = std::mem::take(&mut self.world.numbers);
        let is_on = |key: &str| self.world.options.iter().find(|o| o.key == key).is_some_and(|o| self.option_value(o) != 0);
        let mut changed = false;
        for n in &mut numbers {
            let on = n.bases.iter().map(|b| is_on(&b.0)).collect();
            let balance = self.changes(&n.tag).0.get(KEY).copied().unwrap_or(0);
            changed |= n.choose_bases(on, balance);
        }
        self.world.numbers = numbers;
        if changed {
            self.lists.borrow_mut().remove("subject-list");
        }
    }

    /// The usual numbers are the original's, or those of a base.
    fn usual_text(&self, texts: [&'static str; 2]) -> &'static str {
        let is_based = self.numbers_of().is_some_and(|n| n.on.contains(&true) || n.balance != 0);
        texts[usize::from(is_based)]
    }

    fn numbers_of(&self) -> Option<&Numbers> {
        let l = &self.at.numbers.list;
        let of = |tag: &str| self.world.numbers.iter().find(|n| n.tag == tag);
        of(self.game_of(l)).or_else(|| of(tag(self.world.only?))).or(self.world.numbers.first())
    }

    fn changes(&self, game: &str) -> Changes {
        let p = self.world.presets.get(self.world.preset);
        p.and_then(|p| p.numbers.get(game)).cloned().unwrap_or_default()
    }

    pub(crate) fn field_name(&self, n: &Numbers, s: &Stat) -> String {
        if let Some(name) = n.fields.get(&s.field) {
            return name.clone();
        }
        let key = format!("stat-{}", s.field.replace(['.', '_'], "-"));
        let text = self.theirs(&key);
        if text == key { readable(&s.field) } else { text }
    }

    pub(crate) fn subject_name(&self, n: &Numbers, s: &Stat) -> String {
        let title = n.titles.get(&format!("{}:{}", kind(s.subject), s.of)).or_else(|| n.titles.get(&s.of));
        let Some(title) = title else { return readable(&s.of) };
        // (soldiers of all levels are called the same)
        match s.of.rsplit_once("_0").filter(|(_, level)| s.subject == Subject::Unit && level.len() == 1) {
            // (if the game's own name does not say it)
            Some((_, level)) if !title.ends_with(level) => format!("{title} {level}"),
            _ => title.clone(),
        }
    }

    /// The tribe that is chosen.
    fn tribe_chosen(&self, n: &Numbers) -> Option<u8> {
        self.at.numbers.tribe.checked_sub(1).and_then(|t| n.tribes.get(t)).copied()
    }

    pub(crate) fn name_in(&self, n: &Numbers, tribe: u8) -> String {
        use wusel_match::{GameId, setup::Tribe};
        let Some(game) = GameId::ALL.into_iter().find(|g| crate::world::tag(*g) == n.tag) else { return String::new() };
        let tribe = Tribe { game, number: tribe };
        let name = self.tribe_name(tribe);
        // (there are Romans in two games)
        if tribe.is_adopted() { format!("{name} ({})", crate::world::badge(crate::world::tag(tribe.home().game))) } else { name }
    }

    fn row_of(s: &Stat) -> String {
        format!("subject:{}:{}", kind(s.subject), s.of)
    }

    /// The one number that stands for many others has a place of its own.
    fn stats_listed(n: &Numbers) -> impl Iterator<Item = &Stat> {
        n.stats.iter().filter(|s| s.unit != Unit::Balance)
    }

    /// The balances of others that numbers can begin with: none, the newest ones, and the one that is
    /// chosen now if it is another. Their numbers.
    fn balances_at_hand(&self, n: &Numbers) -> Vec<i32> {
        let newest = balances::newest().filter_map(|p| balances::chosen(p.all_numbers()));
        let mut all: Vec<i32> = std::iter::once(0).chain(newest.filter(|b| balances::find(&n.tag, b.number).is_some()).map(|b| b.number)).collect();
        if !all.contains(&n.balance) {
            all.push(n.balance);
        }
        all
    }

    fn balance_of(&self, n: &Numbers, number: i32) -> String {
        match balances::find(&n.tag, number) {
            // (the newest have no day: that is what the others are for)
            Some(b) => self.balance_name(b, !balances::is_newest(b)),
            None if number == 0 => self.t("original"),
            None => format!("? ({number})"),
        }
    }

    fn choose_balance(&mut self, ui: &mut Ui, at: usize) {
        self.set_numbers(ui, |m, n, c| {
            match m.balances_at_hand(n).get(at) {
                Some(0) | None => _ = c.0.remove(KEY),
                Some(b) => _ = c.0.insert(KEY.into(), *b),
            };
        });
        self.choose_bases();
    }

    fn subject_items(&self, n: &Numbers) -> Items {
        let shown = &self.at.numbers;
        self.kept("subject-list", &shown.list, || {
            let (tribe, changes) = (self.tribe_chosen(n), self.changes(&n.tag));
            // in the order of the game, each with its numbers
            let mut rows: Vec<(&Stat, BTreeSet<&str>, bool)> = Vec::new();
            let mut at = std::collections::HashMap::new();
            for s in Menu::stats_listed(n).filter(|s| tribe.is_none() || s.tribe.is_none() || s.tribe == tribe) {
                let i = *at.entry((kind(s.subject), s.of.as_str())).or_insert_with(|| {
                    rows.push((s, BTreeSet::new(), false));
                    rows.len() - 1
                });
                if changes.value(s) != s.original {
                    rows[i].1.insert(&s.name);
                }
                // the word may be one of its numbers
                rows[i].2 |= !shown.list.text.is_empty() && Menu::fits(&shown.list.text, &[&self.subject_name(n, s), &self.field_name(n, s)]);
            }
            let fits = |r: &&(&Stat, BTreeSet<&str>, bool)| (shown.list.text.trim().is_empty() || r.2) && (!shown.only_changed || !r.1.is_empty());
            let make = |(s, changed, _): &(&Stat, BTreeSet<&str>, bool)| Item {
                note: if changed.is_empty() { self.t(kind(s.subject)) } else { self.tw("changed-count", &[("n", &changed.len().to_string())]) }.into(),
                sign: (!changed.is_empty()).then_some(Sign::Star),
                pic: self.pic(Picture::Subject(n.tag.clone(), tribe, s.subject, s.of.clone())),
                ..Item::new(self.id(&Menu::row_of(s)), &self.subject_name(n, s))
            };
            rows.iter().filter(fits).map(make).collect()
        })
    }

    /// The numbers of a subject, one line per name.
    fn lines<'a>(&self, n: &'a Numbers, row: &str) -> Vec<Line<'a>> {
        let tribe = self.tribe_chosen(n);
        let mut out: Vec<Line> = Vec::new();
        for s in Menu::stats_listed(n).filter(|s| Menu::row_of(s) == row && (tribe.is_none() || s.tribe.is_none() || s.tribe == tribe)) {
            match out.iter_mut().find(|l| l.stats[0].name == s.name) {
                Some(l) => l.stats.push(s),
                None => out.push(Line { stats: vec![s], all: tribe.is_none() }),
            }
        }
        // a number of its own counts for a tribe, not that of all the others
        for l in out.iter_mut().filter(|l| tribe.is_some() && l.stats.iter().any(|s| s.tribe.is_some())) {
            l.stats.retain(|s| s.tribe.is_some());
        }
        out
    }

    pub(crate) fn number_text(&self, s: &Stat, v: i32) -> String {
        let (per, unit) = shown(s.unit);
        if s.unit == Unit::Switch { self.t(if v != 0 { "on" } else { "off" }) } else { self.decimal(&format!("{}{}", v as f32 / per, unit.trim_end())) }
    }

    fn number_entry(&self, n: &Numbers, l: &Line, c: &Changes) -> Entry {
        let (s, v) = (l.stats[0], l.value(c));
        let (per, unit) = shown(s.unit);
        let (from, to) = (l.stats.iter().map(|s| s.min).min().unwrap_or(0), l.stats.iter().map(|s| s.max).max().unwrap_or(0));
        let value = match s.unit {
            Unit::Switch => Value::Switch(v != 0),
            _ => {
                let step = step(from, to).max(if s.unit == Unit::Milliseconds { 100 } else { 1 });
                Value::Slider { v: v as f32 / per, from: from as f32 / per, to: to as f32 / per, step: step as f32 / per, unit: unit.into() }
            }
        };
        let of_tribe = |t: Option<u8>| t.map_or_else(|| self.t("all-tribes"), |t| self.name_in(n, t));
        let same = l.stats.iter().all(|x| x.original == s.original);
        let original = if same {
            self.number_text(s, s.original)
        } else {
            l.stats.iter().map(|s| format!("{} {}", of_tribe(s.tribe), self.number_text(s, s.original))).collect::<Vec<_>>().join(", ")
        };
        let mut help = self.tw(self.usual_text(["number-help", "number-help-based"]), &[("value", &original)]);
        if let Some(meaning) = n.helps.get(&s.field) {
            help = format!("{meaning} {help}");
        }
        if l.mixed(c) {
            let all: Vec<String> = l.stats.iter().map(|s| format!("{} {}", of_tribe(s.tribe), self.number_text(s, c.value(s)))).collect();
            help = format!("{} {help}", self.tw("number-mixed", &[("values", &all.join(", "))]));
        }
        if self.at.numbers.tribe > 0 && s.tribe.is_none() {
            help = format!("{help} {}", self.t("number-all-tribes"));
        }
        let mut name = self.field_name(n, s);
        if l.mixed(c) {
            name = format!("{name} (≠)");
        }
        Entry {
            changed: l.changed(c),
            off: self.world.preset_fixed.is_some(),
            ..Entry::new(self.id(&format!("stat:{}", s.name)), &name, &help, value)
        }
    }

    /// Go to the numbers of a game, only those that are changed.
    pub(crate) fn show_changed_numbers(&mut self, ui: &mut Ui, tag: &str) {
        self.at.numbers = Shown { list: List { game: tag.into(), ..List::default() }, only_changed: true, ..Shown::default() };
        self.open(ui, "numbers");
    }

    /// All values of one game.
    pub(crate) fn show_numbers_of(&mut self, ui: &mut Ui, tag: &str) {
        self.at.numbers = Shown { list: List { game: tag.into(), ..List::default() }, ..Shown::default() };
        self.open(ui, "numbers");
    }

    /// What is not the same in two sets of changes, in words: at most `most` lines and one more.
    pub(crate) fn number_differences(&self, game: &str, here: &Changes, there: &Changes, most: usize) -> Vec<String> {
        let names: BTreeSet<&String> = here.0.keys().chain(there.0.keys()).filter(|n| here.0.get(*n) != there.0.get(*n)).collect();
        let known = self.world.numbers.iter().find(|n| n.tag == game);
        let line = |full: &String| {
            let (tribe, name) = match full.split_once('/') {
                Some((t, name)) if t.parse::<u8>().is_ok() => (t.parse().ok(), name),
                _ => (None, full.as_str()),
            };
            let of = |c: &Changes| c.0.get(full).copied();
            let stat = known.and_then(|n| {
                let fits = |(_, s): &(usize, &Stat)| s.name == name || s.old.contains(&name);
                let mut all = n.stats.iter().enumerate().filter(fits);
                Some((n, all.clone().find(|(_, s)| s.tribe == tribe).or_else(|| all.next())?))
            });
            let Some((n, (at, s))) = stat else {
                let value = |v: Option<i32>| v.map_or_else(|| self.t("original"), |v| v.to_string());
                return Some(Menu::difference(name, &value(of(there)), &value(of(here))));
            };
            // (either may have a balance of its own, and somebody may have changed it to what it is anyway)
            let value = |c: &Changes| of(c).unwrap_or_else(|| n.usual_with(at, c.0.get(KEY).copied().unwrap_or(0)));
            let (from, to) = (value(there), value(here));
            if from == to {
                return None;
            }
            let mut title = format!("{}, {}", self.subject_name(n, s), self.field_name(n, s));
            if let Some(t) = tribe.filter(|_| n.tribes.len() > 1) {
                title = format!("{} ({}), {}", self.subject_name(n, s), self.name_in(n, t), self.field_name(n, s));
            }
            if s.unit == Unit::Balance {
                return Some(Menu::difference(&self.t("numbers-balance"), &self.balance_of(n, from), &self.balance_of(n, to)));
            }
            Some(Menu::difference(&title, &self.number_text(s, from), &self.number_text(s, to)))
        };
        let most = most.max(1);
        let mut lines: Vec<String> = names.iter().take(most).filter_map(|n| line(n)).collect();
        if names.len() > most {
            lines.push(format!("… (+{})", names.len() - most));
        }
        lines
    }

    pub(crate) fn numbers(&self) -> Page {
        let shown = &self.at.numbers;
        let mut p = Page::new("numbers", "numbers", &self.t("numbers"));
        let Some(n) = self.numbers_of() else { return p.with("story", self.empty("numbers-none", "numbers-none-text")) };
        let items = self.subject_items(n);
        let changes = self.changes(&n.tag);
        let chosen = self.chosen_row(&items, &shown.list);
        match &chosen {
            Some(row) => {
                let lines = self.lines(n, row);
                let entries: Vec<Entry> = lines.iter().map(|l| self.number_entry(n, l, &changes)).collect();
                let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
                p = p.with("main", Body::Options(entries.into())).with("list", Body::Items(items)).first(first);
            }
            None => {
                let (title, text) = if shown.only_changed { ("numbers-unchanged", "numbers-unchanged-text") } else { ("no-hits", "no-hits-text") };
                p = p.with("story", self.empty(title, text));
            }
        }
        if self.world.numbers.len() > 1 {
            let names = self.world.numbers.iter().map(|n| badge(&n.tag).to_string()).collect();
            let at = self.world.numbers.iter().position(|x| x.tag == n.tag).unwrap_or(0);
            p = p.with("game", Body::Pick(Pick { tabs: true, ..self.pick("game", "", names, at) }));
        }
        let mut filter = Vec::new();
        if n.stats.iter().any(|s| s.unit == Unit::Balance) {
            let all = self.balances_at_hand(n);
            let at = all.iter().position(|b| *b == n.balance).unwrap_or(0);
            let names = all.into_iter().map(|b| self.balance_of(n, b).into()).collect();
            let line = Entry::new(self.id("filter:balance"), &self.t("numbers-balance"), &self.t("numbers-balance-help"), Value::Choice { names, at });
            filter.push(Entry { off: self.world.preset_fixed.is_some(), ..line });
        }
        if n.tribes.len() > 1 {
            // a line that opens, not all names next to each other
            let names = std::iter::once(self.t("all-tribes")).chain(n.tribes.iter().map(|t| self.name_in(n, *t))).map(Into::into).collect();
            let value = Value::Choice { names, at: shown.tribe };
            let entry = Entry::new(self.id("tribe"), &self.t("col-tribe"), &self.t("numbers-tribe-help"), value);
            p = p.with("tribe", Body::Options(vec![entry].into()));
        }
        p = p.with("search", self.search("search", &shown.list.text, "search"));
        filter.push(Entry::new(self.id("filter:changed"), &self.t("filter-changed"), "", Value::Switch(shown.only_changed)));
        p = p.with("filter", Body::Options(filter.into())).opening("filter:balance");
        if self.world.preset_fixed.is_none() && own_changes(&changes) > 0 {
            let mut act = Vec::new();
            if chosen.is_some_and(|row| self.lines(n, &row).iter().any(|l| l.changed(&changes))) {
                act.push(self.small("reset-subject", "reset-subject", None));
            }
            act.push(self.small("reset-all", "reset-all", None));
            p = p.with("act", Body::Items(Items::new("numbers-act", act)));
        }
        p = self.with_preset(p);
        p.with("help", Body::Explain(3)).hint(Action::Details, &self.t("hint-type")).hint(Action::Search, &self.t("search"))
    }

    /// Change numbers in the preset.
    fn set_numbers(&mut self, ui: &mut Ui, f: impl FnOnce(&Menu, &Numbers, &mut Changes)) {
        let Some(n) = self.numbers_of() else { return };
        let game = n.tag.clone();
        let old = self.changes(&game);
        let mut new = old.clone();
        f(self, n, &mut new);
        if new == old {
            return;
        }
        let Some(p) = self.own_preset(ui) else { return };
        let all = &mut self.world.presets[p].numbers;
        let back = new.is_empty();
        if back { _ = all.remove(&game) } else { _ = all.insert(game, new) }
        self.save_preset(p);
        self.tidy_preset();
    }

    /// `None`: the original.
    fn set_number(&mut self, ui: &mut Ui, name: &str, value: Option<i32>) {
        let row = self.numbers_row();
        self.set_numbers(ui, |m, n, c| {
            for l in m.lines(n, &row).iter().filter(|l| l.stats[0].name == name) {
                l.set(c, value);
            }
        });
    }

    fn numbers_row(&self) -> String {
        let Some(n) = self.numbers_of() else { return String::new() };
        self.chosen_row(&self.subject_items(n), &self.at.numbers.list).map_or(String::new(), |r| r.to_string())
    }

    /// Of one subject, or all of this game.
    pub(crate) fn reset_numbers(&mut self, ui: &mut Ui, row: Option<&str>) {
        self.set_numbers(ui, |m, n, c| match row {
            Some(row) => m.lines(n, row).iter().for_each(|l| l.set(c, None)),
            None => c.0.retain(|name, _| name == KEY),
        });
    }

    pub(crate) fn typed_number(&mut self, ui: &mut Ui, name: &str, typed: Option<&str>) {
        let Some(typed) = typed else { return self.set_number(ui, name, None) };
        let Some(unit) = self.numbers_of().and_then(|n| n.stats.iter().find(|s| s.name == name)).map(|s| s.unit) else { return };
        let number = typed.trim().trim_end_matches(['s', '%', ' ', '\u{a0}']).replace(',', ".").parse::<f32>().ok().filter(|v| v.is_finite());
        let Some(v) = number else {
            let text = self.t("number-wrong");
            return self.error(ui, &text);
        };
        let row = self.numbers_row();
        let limits = self.numbers_of().map(|n| {
            let l = self.lines(n, &row);
            let of = |s: &&Stat| s.name == name;
            let all: Vec<&Stat> = l.iter().flat_map(|l| l.stats.iter().copied()).filter(|s| of(s)).collect();
            (all.iter().map(|s| s.min).min().unwrap_or(0), all.iter().map(|s| s.max).max().unwrap_or(0))
        });
        let (min, max) = limits.unwrap_or((0, 0));
        let v = ((v * shown(unit).0).round() as i32).clamp(min, max.max(min));
        self.set_number(ui, name, Some(v));
    }

    pub(crate) fn on_numbers(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "game") => {
                if let Some(x) = self.world.numbers.get(*n) {
                    self.at.numbers = Shown { list: List { game: x.tag.clone(), ..List::default() }, ..Shown::default() };
                }
            }
            (What::Choose(n), "tribe") => self.at.numbers.tribe = *n,
            (What::Choose(n), "filter:balance") => self.choose_balance(ui, *n),
            (What::Press, "filter:balance") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Choose(n), "preset") => self.step_preset(*n),
            (What::Press, "preset") => self.choose_preset(ui, false),
            (What::Text(t), "search") => self.at.numbers.list.text = t.clone(),
            (What::Switch(on), "filter:changed") => self.at.numbers.only_changed = *on,
            (What::Press, "reset-subject") => {
                let row = self.numbers_row();
                self.reset_numbers(ui, Some(&row));
            }
            (What::Press, "reset-all") => {
                let q = self.question("reset-all", "ask-reset-all", &["no", "reset"]);
                self.over(ui, None, Place::Center, Over::Ask(q, Then::ResetNumbers));
            }
            (What::Press, _) if name.starts_with("subject:") => self.at.numbers.list.chosen = name.into(),
            (What::Switch(on), _) if name.starts_with("stat:") => self.set_number(ui, &name[5..], Some(*on as i32)),
            (What::Slide(v), _) if name.starts_with("stat:") => {
                let of = self.numbers_of().and_then(|n| n.stats.iter().find(|s| s.name == name[5..]));
                if let Some(per) = of.map(|s| shown(s.unit).0) {
                    self.set_number(ui, &name[5..], Some((v * per).round() as i32));
                }
            }
            (What::More, _) if name.starts_with("stat:") => self.type_number(ui, &name[5..]),
            _ => {}
        }
    }

    /// Exactly this number.
    fn type_number(&mut self, ui: &mut Ui, name: &str) {
        let Some(n) = self.numbers_of() else { return };
        let row = self.numbers_row();
        let lines = self.lines(n, &row);
        let Some(l) = lines.iter().find(|l| l.stats[0].name == name).filter(|_| self.world.preset_fixed.is_none()) else { return };
        let (s, v) = (l.stats[0], l.value(&self.changes(&n.tag)));
        let now = self.decimal(&(v as f32 / shown(s.unit).0).to_string());
        let title = format!("{}: {}", self.subject_name(n, s), self.field_name(n, s));
        let text = self.tw(self.usual_text(["number-range", "number-range-based"]), &[("from", &self.number_text(s, s.min)), ("to", &self.number_text(s, s.max)), ("value", &self.number_text(s, s.original))]);
        let q = Question { title, text, input: Some((now, String::new(), 12)), code: true, ..self.question("", "", &["cancel", "original", "ok"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Number(name.into())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps() {
        assert_eq!([(0, 20), (0, 200), (0, 400), (0, 1000), (0, 2000), (0, 100_000)].map(|(a, b)| step(a, b)), [1, 1, 2, 5, 10, 500]);
        assert!(step(i32::MIN, i32::MAX) > 0);
    }

    #[test]
    fn names() {
        assert_eq!(readable("BUILDING_WOODCUTTER_HUT"), "Woodcutter hut");
        assert_eq!(readable("cost.boards"), "Cost boards");
        assert_eq!(readable(""), "");
    }
}
