// SPDX-License-Identifier: GPL-3.0-or-later

//! Every number of every building and unit, to change. What is changed belongs
//! to the preset.

use super::List;
use crate::{
    menu::{Menu, Over, Then},
    world::*,
};
use std::collections::{BTreeMap, BTreeSet};
use wusel_input::action::Action;
use wusel_options::balances::{self, KEY, own_changes};
use wusel_stats::{Changes, Stat, Subject, Unit};
use wusel_ui::{
    node::{Column, Len, Sign, id},
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Shown {
    pub list: List,
    /// 0: all tribes, else the number in `Numbers::tribes` plus 1.
    pub tribe: usize,
    /// 0: everything, 1: only what is changed, then one of the [`PARTS`].
    pub show: usize,
    /// The name of the number that is shown for each tribe.
    pub open: String,
    /// Not only what most people want to change ([`WANTED`]).
    pub more: bool,
    /// Side by side: the tribes of which game, 0: of this one.
    pub peoples: usize,
    pub several: Several,
}

/// Many numbers at once.
pub struct Several {
    /// One of [`Menu::fields_shown`].
    pub field: usize,
    pub percent: i32,
}

impl Default for Several {
    fn default() -> Self {
        Self { field: 0, percent: 100 }
    }
}

/// What people look for, each with the text `numbers-part-…`.
pub(super) const PARTS: [&str; 6] = ["costs", "soldiers", "food", "work", "people", "magic"];

/// What most people want to change first. A name with a dot at its end stands for all that begin so.
/// Everything else is one step further, see [`Menu::folded`].
const WANTED: [&str; 41] = [
    "cost.", "ammo.cost.", "mana", "time", "work.time", "attack.time", "pause", "output", "load", "store", "ammo", "health", "door", "strength", "damage", "armor", "armour",
    "bonus", "heal", "range", "range.max", "chance", "duration", "amount.max", "step", "way", "residents", "garrison", "garrison.swordsmen", "garrison.bowmen", "territory", "start.", "food",
    // of the whole game
    "construction.time", "workers.step", "settlers.limit", "helpers.limit", "growth.trees", "growth.crops", "mines.favourite", "attack.distance",
];
/// Fewer than these are not worth a step of their own.
const FOLD: usize = 3;

/// So many things there are to choose from for [`Shown::show`].
pub(crate) const SHOWN: usize = 2 + PARTS.len();

/// Which of the [`PARTS`] a number belongs to.
pub(super) fn part_of(s: &Stat) -> &'static str {
    let first = s.field.split('.').next().unwrap_or_default();
    let has = |words: &[&str]| words.contains(&first);
    if s.subject == Subject::Spell || s.field.contains("mana") || has(&["spells", "priests", "teleport", "enslave", "rot"]) {
        return "magic";
    }
    if has(&["cost", "construction", "founding", "sites", "work_per_unit"]) {
        return if s.subject == Subject::Unit { "soldiers" } else { "costs" };
    }
    if has(&["mines", "food", "input", "meals", "rest", "resources", "growth", "crops", "fish", "share", "stored", "more", "animals", "idle"]) {
        return "food";
    }
    if has(&["residents", "settlers", "helpers", "start", "bearers", "seats"]) {
        return "people";
    }
    let work = ["step", "steps", "time", "pause", "output", "store", "stacks", "pile", "load", "mountains", "trails", "workers", "probes", "exploration", "way", "radius", "miss", "buildings"];
    if has(&work) { "work" } else { "soldiers" }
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

pub(super) fn kind(s: Subject) -> &'static str {
    match s {
        Subject::Building => "building",
        Subject::Unit => "unit",
        Subject::Good => "good",
        Subject::Spell => "spell",
        Subject::General => "general",
    }
}

/// How finely a number can be typed: a thousandth of a second, or one of whatever it counts.
fn fine(unit: Unit) -> f32 {
    if unit == Unit::Milliseconds { 0.001 } else { 1.0 }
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

/// Whose numbers these are.
pub(super) fn game_of_numbers(n: &Numbers) -> Option<wusel_match::GameId> {
    wusel_match::GameId::ALL.into_iter().find(|g| tag(*g) == n.tag)
}

/// One line: the same number of one tribe, or of all of them.
#[derive(Clone)]
pub(super) struct Line<'a> {
    stats: Vec<&'a Stat>,
    all: bool,
}

impl<'a> Line<'a> {
    pub(super) fn first(&self) -> &'a Stat {
        self.stats[0]
    }

    /// What a tribe has: a number of its own, or the one of all.
    pub(super) fn of(&self, tribe: u8) -> Option<&'a Stat> {
        self.stats.iter().find(|s| s.tribe == Some(tribe)).or_else(|| self.stats.iter().find(|s| s.tribe.is_none())).copied()
    }

    /// No tribe pays with this.
    pub(super) fn is_free(&self) -> bool {
        self.stats[0].field.contains("cost.") && self.stats.iter().all(|s| s.original == 0)
    }

    /// Most people want to change it.
    fn wanted(&self) -> bool {
        let field = self.stats[0].field.as_str();
        !self.is_free() && WANTED.iter().any(|w| if w.ends_with('.') { field.starts_with(w) } else { field == *w })
    }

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

    /// Those of the games that are offered.
    pub(super) fn offered_numbers(&self) -> Vec<&Numbers> {
        self.world.numbers.iter().filter(|n| self.world.offers(&n.tag)).collect()
    }

    pub(super) fn numbers_of(&self) -> Option<&Numbers> {
        let (l, all) = (&self.at.numbers.list, self.offered_numbers());
        let of = |tag: &str| all.iter().find(|n| n.tag == tag);
        of(self.game_of(l)).or_else(|| of(tag(self.world.only?))).or(all.first()).copied()
    }

    pub(super) fn changes(&self, game: &str) -> Changes {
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
        // (a spell is called something else in each tribe)
        let own = self.tribe_chosen(n).and_then(|t| n.titles.get(&format!("{}@{t}", s.of)));
        let title = own.or_else(|| n.titles.get(&format!("{}:{}", kind(s.subject), s.of))).or_else(|| n.titles.get(&s.of));
        let Some(title) = title else { return readable(&s.of) };
        // (soldiers of all levels are called the same)
        match s.of.rsplit_once("_0").filter(|(_, level)| s.subject == Subject::Unit && level.len() == 1) {
            // (if the game's own name does not say it)
            Some((_, level)) if !title.ends_with(level) => format!("{title} {level}"),
            _ => title.clone(),
        }
    }

    /// What each tribe calls it, where that differs: "Romans: Shortcut, …".
    fn names_by_tribe(&self, n: &Numbers, s: &Stat) -> String {
        let one = |t: &u8| Some(format!("{}: {}", self.name_in(n, *t), n.titles.get(&format!("{}@{t}", s.of))?));
        n.tribes.iter().filter_map(one).collect::<Vec<_>>().join(", ")
    }

    /// What it means, and what it is counted in.
    pub(super) fn meaning(&self, n: &Numbers, s: &Stat) -> String {
        let unit = match s.unit {
            Unit::Pieces => "number-in-pieces",
            Unit::Milliseconds => "number-in-seconds",
            Unit::Percent => "number-in-percent",
            Unit::Points => "number-in-points",
            Unit::Fields => "number-in-fields",
            Unit::Switch | Unit::Balance => return n.help(s).unwrap_or_default().to_string(),
        };
        match n.help(s) {
            Some(help) => format!("{help} {}", self.t(unit)),
            None => self.t(unit),
        }
    }

    /// The tribe that is chosen.
    fn tribe_chosen(&self, n: &Numbers) -> Option<u8> {
        // (side by side there are all of them)
        let at = if self.page() == "compare" { 0 } else { self.at.numbers.tribe };
        at.checked_sub(1).and_then(|t| n.tribes.get(t)).copied()
    }

    pub(crate) fn name_in(&self, n: &Numbers, tribe: u8) -> String {
        let Some(game) = game_of_numbers(n) else { return String::new() };
        let tribe = wusel_match::setup::Tribe { game, number: tribe };
        let name = self.tribe_name(tribe);
        // (there are Romans in two games)
        if tribe.is_adopted() { format!("{name} ({})", crate::world::badge(crate::world::tag(tribe.home().game))) } else { name }
    }

    fn row_of(s: &Stat) -> String {
        format!("subject:{}:{}", kind(s.subject), s.of)
    }

    /// Whether the part that is shown has this number.
    fn is_shown(&self, s: &Stat) -> bool {
        self.at.numbers.show.checked_sub(2).and_then(|p| PARTS.get(p)).is_none_or(|p| part_of(s) == *p)
    }

    /// The one number that stands for many others has a place of its own.
    fn stats_listed(n: &Numbers) -> impl Iterator<Item = &Stat> {
        n.stats.iter().filter(|s| s.unit != Unit::Balance)
    }

    /// The balances that numbers can begin with: the newest ones, the one that is chosen now if it is
    /// another, and at the bottom none, which is the original. Their numbers.
    fn balances_at_hand(&self, n: &Numbers) -> Vec<i32> {
        let newest = balances::newest().filter_map(|p| balances::chosen(p.all_numbers()));
        let mut all: Vec<i32> = newest.filter(|b| balances::find(&n.tag, b.number).is_some()).map(|b| b.number).collect();
        if n.balance != 0 && !all.contains(&n.balance) {
            all.push(n.balance);
        }
        all.push(0);
        all
    }

    fn balance_of(&self, n: &Numbers, number: i32) -> String {
        match balances::find(&n.tag, number) {
            // (the newest have no day: that is what the others are for)
            Some(b) => self.balance_name(b, !balances::is_newest(b)),
            None if number == 0 => self.t(if n.tag == tag(wusel_match::GameId::S4) { "balance-original" } else { "original" }),
            None => format!("? ({number})"),
        }
    }

    /// Whose numbers these are at first.
    fn first_balance(&self, n: &Numbers) -> String {
        format!("{}: {}", self.t("numbers-balance"), self.balance_of(n, n.balance))
    }

    pub(crate) fn balance_items(&self) -> Option<Items> {
        let n = self.numbers_of()?;
        let all = self.balances_at_hand(n);
        let chosen = all.iter().position(|b| *b == n.balance);
        let item = |(at, b): (usize, &i32)| Item { rank: Rank::Small, ..Item::new(self.id(&format!("choice:{at}")), &self.balance_of(n, *b)) };
        Some(Items { chosen, ..Items::new("choice", all.iter().enumerate().map(item).collect()) })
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

    pub(super) fn subject_items(&self, n: &Numbers) -> Items {
        let shown = &self.at.numbers;
        self.kept("subject-list", &shown.list, || {
            let (tribe, changes) = (self.tribe_chosen(n), self.changes(&n.tag));
            // in the order of the game, each with its numbers
            let mut rows: Vec<(&Stat, BTreeSet<&str>, bool)> = Vec::new();
            let mut at = std::collections::HashMap::new();
            // (the same words for hundreds of numbers)
            let mut words: BTreeMap<&str, [String; 2]> = BTreeMap::new();
            let searched = !shown.list.text.trim().is_empty();
            for s in Menu::stats_listed(n).filter(|s| (tribe.is_none() || s.tribe.is_none() || s.tribe == tribe) && self.is_shown(s)) {
                let i = *at.entry((kind(s.subject), s.of.as_str())).or_insert_with(|| {
                    rows.push((s, BTreeSet::new(), false));
                    rows.len() - 1
                });
                if changes.value(s) != s.original {
                    rows[i].1.insert(&s.name);
                }
                // the word may be one of its numbers
                if searched && !rows[i].2 {
                    let [field, means] = words.entry(&s.field).or_insert_with(|| [self.field_name(n, s), n.help(s).unwrap_or_default().to_string()]);
                    rows[i].2 = Menu::fits(&shown.list.text, &[&self.subject_name(n, s), field, means, &self.names_by_tribe(n, s)]);
                }
            }
            // who looks for fights means soldiers first, not how much a hut bears
            if shown.show.checked_sub(2).is_some_and(|p| PARTS.get(p) == Some(&"soldiers")) {
                rows.sort_by_key(|r| r.0.subject != Subject::Unit);
            }
            let fits = |r: &&(&Stat, BTreeSet<&str>, bool)| (!searched || r.2) && (shown.show != 1 || !r.1.is_empty());
            let make = |(s, changed, _): &(&Stat, BTreeSet<&str>, bool)| Item {
                note: if changed.is_empty() { self.t(kind(s.subject)) } else { self.tw("changed-count", &[("n", &changed.len().to_string())]) }.into(),
                sign: (!changed.is_empty()).then_some(Sign::Star),
                pic: self.pic(Picture::Subject(n.tag.clone(), tribe, s.subject, s.of.clone())),
                help: if tribe.is_none() { self.names_by_tribe(n, s) } else { String::new() }.into(),
                ..Item::new(self.id(&Menu::row_of(s)), &self.subject_name(n, s))
            };
            rows.iter().filter(fits).map(make).collect()
        })
    }

    /// The numbers of a subject, one line per name.
    pub(super) fn lines<'a>(&self, n: &'a Numbers, row: &str) -> Vec<Line<'a>> {
        let tribe = self.tribe_chosen(n);
        let mut out: Vec<Line> = Vec::new();
        for s in Menu::stats_listed(n).filter(|s| Menu::row_of(s) == row && (tribe.is_none() || s.tribe.is_none() || s.tribe == tribe) && self.is_shown(s)) {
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

    /// The line with this id: `name`, or `2/name` for one tribe of a line for all. (Where all of them have
    /// the same number it is theirs, whoever asks.)
    fn line_at<'a>(&self, n: &'a Numbers, row: &str, id: &str) -> Option<Line<'a>> {
        let (tribe, name) = match id.split_once('/') {
            Some((t, name)) => (Some(t.parse::<u8>().ok()?), name),
            None => (None, id),
        };
        let mut line = self.lines(n, row).into_iter().find(|l| l.stats[0].name == name)?;
        if tribe.is_some() && line.stats.iter().any(|s| s.tribe.is_some()) {
            line.stats.retain(|s| s.tribe == tribe);
            line.all = false;
        }
        (!line.stats.is_empty()).then_some(line)
    }

    /// "2", or "1 – 3" where the tribes do not have the same.
    fn line_text(&self, l: &Line, of: impl Fn(&Stat) -> i32) -> String {
        let all: Vec<i32> = l.stats.iter().map(|s| of(s)).collect();
        let (least, most) = (all.iter().min().copied().unwrap_or(0), all.iter().max().copied().unwrap_or(0));
        match l.stats[0].unit {
            _ if least == most => self.number_text(l.stats[0], least),
            Unit::Switch => format!("{} / {}", self.t("on"), self.t("off")),
            _ => format!("{} – {}", self.number_text(l.stats[0], least), self.number_text(l.stats[0], most)),
        }
    }

    fn original_text(&self, l: &Line) -> String {
        self.tw(self.usual_text(["number-help", "number-help-based"]), &[("value", &self.line_text(l, |s| s.original))])
    }

    fn tribe_of(&self, n: &Numbers, s: &Stat) -> String {
        s.tribe.map_or_else(|| self.t("all-tribes"), |t| self.name_in(n, t))
    }

    fn number_entry(&self, n: &Numbers, l: &Line, c: &Changes, (id, name): (&str, &str)) -> Entry {
        let (s, v) = (l.stats[0], l.value(c));
        let (per, unit) = shown(s.unit);
        let (from, to) = (l.stats.iter().map(|s| s.min).min().unwrap_or(0), l.stats.iter().map(|s| s.max).max().unwrap_or(0));
        let value = match s.unit {
            Unit::Switch => Value::Switch(v != 0),
            _ => {
                let step = step(from, to);
                Value::Slider { v: v as f32 / per, from: from as f32 / per, to: to as f32 / per, step: step as f32 / per, unit: unit.into() }
            }
        };
        let original = self.original_text(l);
        let mut help = format!("{} {original}", self.meaning(n, s));
        if self.at.numbers.tribe > 0 && s.tribe.is_none() {
            help = format!("{help} {}", self.t("number-all-tribes"));
        }
        Entry {
            changed: l.changed(c),
            off: self.world.preset_fixed.is_some(),
            fine: fine(s.unit),
            undo: Some((self.id(&format!("back:{id}")), original.into())),
            ..Entry::new(self.id(&format!("stat:{id}")), name, help.trim(), value)
        }
    }

    /// One number. Where the tribes do not have the same it opens: a line for all of them, and one each.
    fn number_entries(&self, n: &Numbers, l: &Line, c: &Changes) -> Vec<Entry> {
        let s = l.stats[0];
        let (id, name) = (s.name.as_str(), self.field_name(n, s));
        let open = l.all && l.stats.len() > 1 && self.at.numbers.open == s.name;
        if !open && !(l.all && l.mixed(c)) {
            return vec![self.number_entry(n, l, c, (id, &name))];
        }
        let help = format!("{} {}", self.meaning(n, s), self.t(if open { "number-close" } else { "number-open" }));
        let says = if open { self.t("close") } else { self.line_text(l, |s| c.value(s)) };
        let head = Entry { changed: l.changed(c) && !open, ..Entry::new(self.id(&format!("open:{id}")), &name, help.trim(), Value::Press(says.into())) };
        let mut all = vec![head];
        if open {
            let mut whole = self.number_entry(n, l, c, (id, &self.t("all-tribes")));
            whole.help = self.t("number-for-all").into();
            all.push(whole);
            for s in &l.stats {
                let one = Line { stats: vec![*s], all: false };
                let tribe = s.tribe.map_or_else(String::new, |t| format!("{t}/"));
                all.push(self.number_entry(n, &one, c, (&format!("{tribe}{id}"), &self.tribe_of(n, s))));
            }
        }
        all
    }

    /// The lines without those that few people want to change, and how many these are: 0 if all of them
    /// are there. What is changed or open is never left out, nor what somebody looks for.
    fn folded<'a>(&self, n: &Numbers, lines: &[Line<'a>], c: &Changes) -> (Vec<Line<'a>>, Vec<Line<'a>>) {
        let shown = &self.at.numbers;
        let searched = lines.iter().any(|l| self.is_searched(n, l));
        let first = |l: &Line| match shown.show {
            _ if l.changed(c) || shown.open == l.stats[0].name => true,
            _ if searched => self.is_searched(n, l),
            // (the word is in the name of the building: all of its numbers may be meant)
            _ if !shown.list.text.trim().is_empty() => true,
            1 => false,
            0 => l.wanted(),
            // (whoever chose a part wants all of it)
            _ => !l.is_free(),
        };
        let (seen, rest): (Vec<Line>, Vec<Line>) = lines.iter().cloned().partition(first);
        if seen.is_empty() || rest.len() < FOLD { (lines.to_vec(), Vec::new()) } else { (seen, rest) }
    }

    /// Somebody searches for this very number, not only for what has it.
    pub(super) fn is_searched(&self, n: &Numbers, l: &Line) -> bool {
        let (text, s) = (&self.at.numbers.list.text, l.first());
        !text.trim().is_empty() && Menu::fits(text, &[&self.field_name(n, s), n.help(s).unwrap_or_default()])
    }

    /// The numbers of what is chosen: first what most people want, and behind a line the others.
    fn entries_of(&self, n: &Numbers, row: &str, c: &Changes) -> Vec<Entry> {
        let (seen, rest) = self.folded(n, &self.lines(n, row), c);
        let mut all: Vec<Entry> = seen.iter().flat_map(|l| self.number_entries(n, l, c)).collect();
        if !rest.is_empty() {
            let open = self.at.numbers.more;
            let (key, says) = if open { ("numbers-fewer", self.t("close")) } else { ("numbers-more", rest.len().to_string()) };
            all.push(Entry::new(self.id("numbers-more"), &self.t(key), &self.t("numbers-more-help"), Value::Press(says.into())));
            if open {
                all.extend(rest.iter().flat_map(|l| self.number_entries(n, l, c)));
            }
        }
        all
    }

    /// All about one number: what it means, what may be typed, and a table of what the tribes have.
    pub(crate) fn value_sheet(&self, id: &str) -> Option<Page> {
        let n = self.numbers_of()?;
        let l = self.line_at(n, &self.numbers_row(), id)?;
        let (s, c) = (l.stats[0], self.changes(&n.tag));
        let title = format!("{} · {}", self.subject_name(n, s), self.field_name(n, s));
        let mut text = vec![self.meaning(n, s)];
        if s.unit != Unit::Switch {
            text.push(self.tw("number-range", &[("from", &self.number_text(s, s.min)), ("to", &self.number_text(s, s.max))]));
        }
        let by_tribe = l.stats.len() > 1;
        if !by_tribe {
            text.push(self.original_text(&l));
        }
        text.retain(|t| !t.is_empty());
        let mut p = Page::new("behind", "behind", &title);
        // (where they stand side by side there is no line of its own to change it with)
        let here = self.page() == "compare" && !(l.all && l.mixed(&c));
        if here {
            let name = if l.all { self.t("all-tribes") } else { self.tribe_of(n, s) };
            let all = vec![Entry { help: "".into(), ..self.number_entry(n, &l, &c, (id, &name)) }];
            p = p.with("main", Body::Options(all.into()));
        }
        p = p.with("story", Body::Story { title: "".into(), text: text.join("\n").into(), pic: None });
        if by_tribe {
            let column = |key: &str, w, align| Column { title: self.t(key).into(), w, least: 150.0, align, drop: 0, above: false };
            let columns = vec![column("col-tribe", Len::Fill(2.0), 0.0), column("number-now", Len::Fill(1.0), 1.0), column(self.usual_text(["original", "number-usual"]), Len::Fill(1.0), 1.0)];
            let row = |s: &&Stat| Person {
                id: self.id(&format!("tribe-of:{}", s.tribe.map_or(0, i32::from))),
                seat: None,
                who: Who::Here,
                cells: vec![Cell::Name(self.tribe_of(n, s).into()), Cell::Number(self.number_text(s, c.value(s)).into()), Cell::Number(self.number_text(s, s.original).into())],
                under: None,
            };
            p = p.with("list", Body::People(People { id: self.id("number-tribes"), columns, rows: l.stats.iter().map(row).collect() }));
        }
        let mut act = Vec::new();
        if self.world.preset_fixed.is_none() {
            if by_tribe {
                act.push(self.small(&format!("each:{}", s.name), "number-each", None));
            }
            // (a line has its own button for that)
            if l.changed(&c) && !here {
                act.push(self.small(&format!("back:{id}"), "number-back", Some(Sign::Undo)));
            }
        }
        Some(if act.is_empty() { p } else { p.with("act", Body::Items(Items::new("value-act", act))) })
    }

    // ---- several at once ----

    /// The numbers of everything the list shows now.
    fn lines_shown<'a>(&self, n: &'a Numbers) -> Vec<Line<'a>> {
        self.subject_items(n).items.iter().flat_map(|i| self.lines(n, &self.name_of(i.id))).filter(|l| l.stats[0].unit != Unit::Switch).collect()
    }

    /// What they are called, the most frequent first; empty: all costs.
    fn fields_shown(&self, lines: &[Line]) -> Vec<String> {
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        lines.iter().for_each(|l| *count.entry(&l.stats[0].field).or_default() += 1);
        let costs = count.keys().filter(|f| f.starts_with("cost.")).count();
        let mut all: Vec<(&str, usize)> = count.into_iter().collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        (costs > 1).then(String::new).into_iter().chain(all.into_iter().map(|f| f.0.to_string())).collect()
    }

    /// The numbers as they would be then.
    fn several_changed(&self, n: &Numbers) -> (Changes, Vec<String>) {
        let (lines, at) = (self.lines_shown(n), &self.at.numbers.several);
        let fields = self.fields_shown(&lines);
        let mut c = self.changes(&n.tag);
        let Some(field) = fields.get(at.field.min(fields.len().saturating_sub(1))) else { return (c, fields) };
        let of = |l: &&Line| if field.is_empty() { l.stats[0].field.starts_with("cost.") } else { l.stats[0].field == *field };
        for l in lines.iter().filter(of) {
            let new = |s: &Stat, c: &Changes| ((i64::from(c.value(s)) * i64::from(at.percent) + 50).div_euclid(100) as i32).clamp(s.min, s.max);
            let all: Vec<i32> = l.stats.iter().map(|s| new(s, &c)).collect();
            if all.iter().all(|v| *v == all[0]) {
                l.set(&mut c, Some(all[0]));
            } else {
                l.stats.iter().zip(all).for_each(|(s, v)| c.set(s, v));
            }
        }
        (c, fields)
    }

    pub(crate) fn several_sheet(&self) -> Option<Page> {
        let n = self.numbers_of()?;
        let at = &self.at.numbers.several;
        let (new, fields) = self.several_changed(n);
        if fields.is_empty() {
            return None;
        }
        let name = |f: &String| if f.is_empty() { self.t("several-costs") } else { n.stats.iter().find(|s| s.field == *f).map_or_else(String::new, |s| self.field_name(n, s)) };
        let names = fields.iter().map(|f| name(f).into()).collect();
        let what = Entry::new(self.id("several:field"), &self.t("several-what"), &self.t("several-what-help"), Value::Choice { names, at: at.field.min(fields.len() - 1) });
        let value = Value::Slider { v: at.percent as f32, from: 0.0, to: 400.0, step: 10.0, unit: " %".into() };
        let much = Entry { fine: 1.0, ..Entry::new(self.id("several:percent"), &self.t("several-much"), &self.t("several-much-help"), value) };
        let differences = self.number_differences(&n.tag, &new, &self.changes(&n.tag), 60);
        let text = if differences.is_empty() { self.t("several-nothing") } else { differences.join("\n") };
        let mut go = self.main("several-do", "several-do", Some(Sign::Check));
        go.locked = differences.is_empty();
        let title = self.tw("several-title", &[("n", &self.subject_items(n).items.len().to_string())]);
        let p = Page::new("behind", "behind", &title).with("main", Body::Options(vec![what, much].into()));
        Some(p.with("story", Body::Story { title: self.t("several-list").into(), text: text.into(), pic: None }).with("act", Body::Items(Items::new("several-act", vec![go]))))
    }

    /// Go to the numbers of a game, only those that are changed.
    pub(crate) fn show_changed_numbers(&mut self, ui: &mut Ui, tag: &str) {
        self.at.numbers = Shown { list: List { game: tag.into(), ..List::default() }, show: 1, ..Shown::default() };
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

    /// Everything, what is changed, or one of the [`PARTS`].
    pub(super) fn numbers_filter(&self) -> Entry {
        let parts = PARTS.iter().map(|k| self.t(&format!("numbers-part-{k}")));
        let names = [self.t("numbers-part-all"), self.t("filter-changed")].into_iter().chain(parts).map(Into::into).collect();
        Entry::new(self.id("filter:show"), &self.t("numbers-show"), "", Value::Choice { names, at: self.at.numbers.show })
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
                let entries = self.entries_of(n, row, &changes);
                let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
                p = p.with("main", Body::Options(entries.into())).with("list", Body::Items(items)).first(first);
            }
            None => {
                let (title, text) = if shown.show == 1 && shown.list.text.trim().is_empty() { ("numbers-unchanged", "numbers-unchanged-text") } else { ("no-hits", "no-hits-text") };
                p = p.with("story", self.empty(title, text));
            }
        }
        let all = self.offered_numbers();
        if all.len() > 1 {
            let names = all.iter().map(|n| badge(&n.tag).to_string()).collect();
            let at = all.iter().position(|x| x.tag == n.tag).unwrap_or(0);
            p = p.with("game", Body::Pick(Pick { tabs: true, ..self.pick("game", "", names, at) }));
        }
        // (what somebody changed on top of it has a name of its own)
        if n.balance != 0 {
            p = p.note(&self.first_balance(n));
        }
        let mut filter = Vec::new();
        if n.tribes.len() > 1 {
            // a line that opens, not all names next to each other
            let names = std::iter::once(self.t("all-tribes")).chain(n.tribes.iter().map(|t| self.name_in(n, *t))).map(Into::into).collect();
            filter.push(Entry::new(self.id("tribe"), &self.t("col-tribe"), &self.t("numbers-tribe-help"), Value::Choice { names, at: shown.tribe }));
        }
        filter.push(self.numbers_filter());
        p = p.with("search", self.search("search", &shown.list.text, "search"));
        p = p.with("filter", Body::Options(filter.into())).opening("tribe").opening("filter:show");
        let mut act = Vec::new();
        if chosen.is_some() && self.can_compare(n) {
            act.push(self.small("compare", "compare", None));
        }
        if self.world.preset_fixed.is_none() {
            // (whoever came from there goes back)
            if self.before() != "balance" {
                act.push(self.small("balance", "balance", None));
            }
            if !self.number_acts().is_empty() {
                act.push(self.small("other", "presets-other", None));
            }
        }
        if !act.is_empty() {
            p = p.with("act", Body::Items(Items::new("numbers-act", act)));
        }
        p = self.with_preset(p);
        p.with("help", Body::Explain(3)).hint(Action::Confirm, &self.t("hint-type")).hint(Action::Details, &self.t("details")).hint(Action::Search, &self.t("search"))
    }

    /// What few people need, in a list of its own: the page keeps its room for the numbers.
    fn number_acts(&self) -> Vec<&'static str> {
        let Some(n) = self.numbers_of() else { return Vec::new() };
        let changes = self.changes(&n.tag);
        let row = self.numbers_row();
        let mut all = Vec::new();
        if !row.is_empty() {
            all.push("several");
        }
        if self.lines(n, &row).iter().any(|l| l.changed(&changes)) {
            all.push("reset-subject");
        }
        if own_changes(&changes) > 0 {
            all.push("reset-all");
        }
        if n.stats.iter().any(|s| s.unit == Unit::Balance) {
            all.push("first-balance");
        }
        all
    }

    pub(crate) fn number_act_items(&self) -> Items {
        let make = |(n, key): (usize, &&'static str)| {
            let mut item = Item { id: self.id(&format!("choice:{n}")), ..self.small(key, if *key == "first-balance" { "numbers-balance" } else { key }, None) };
            // (whose numbers these are at first)
            if let Some(of) = self.numbers_of().filter(|_| *key == "first-balance") {
                item.name = self.first_balance(of).into();
                item.help = self.t("numbers-balance-help").into();
            }
            item
        };
        Items::new("choice", self.number_acts().iter().enumerate().map(make).collect())
    }

    /// As if there had been a button for it on the page.
    pub(crate) fn number_act_chosen(&mut self, ui: &mut Ui, seat: usize, n: usize) {
        if let Some(what) = self.number_acts().get(n).copied() {
            let e = Event { seat, page: id("numbers"), id: id("other"), index: 0, what: What::Press };
            self.on_numbers(ui, &e, what);
        }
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

    /// `None`: the original. `id`: see [`Menu::line_at`].
    fn set_number(&mut self, ui: &mut Ui, id: &str, value: Option<i32>) {
        let row = self.numbers_row();
        self.set_numbers(ui, |m, n, c| {
            if let Some(l) = m.line_at(n, &row, id) {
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

    pub(crate) fn on_numbers(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "game") => {
                if let Some(game) = self.offered_numbers().get(*n).map(|x| x.tag.clone()) {
                    self.at.numbers = Shown { list: List { game, ..List::default() }, ..Shown::default() };
                }
            }
            (What::Choose(n), "tribe") => self.at.numbers.tribe = *n,
            (What::Choose(n), "filter:show") => self.at.numbers.show = *n,
            (What::Choose(n), "compare:peoples") => self.at.numbers.peoples = *n,
            (What::Press, "compare") => self.open(ui, "compare"),
            (What::Press, "numbers-more") => self.at.numbers.more = !self.at.numbers.more,
            (What::Press, "tribe" | "filter:show" | "compare:peoples") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Choose(n), "filter:balance") => self.choose_balance(ui, *n),
            (What::Press, "first-balance") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose("filter:balance".into(), e.seat)),
            (What::Choose(n), "preset") => self.step_preset(*n),
            (What::Press, "preset") => self.choose_preset(ui, false),
            (What::Text(t), "search") => self.at.numbers.list.text = t.clone(),
            (What::Press, "several") => {
                self.at.numbers.several = Several::default();
                self.over(ui, None, Place::Center, Over::Behind("several".into()));
            }
            (What::Choose(n), "several:field") => self.at.numbers.several.field = *n,
            (What::Slide(v), "several:percent") => self.at.numbers.several.percent = (v.round() as i32).clamp(0, 400),
            (What::Press, "several-do") => {
                self.set_numbers(ui, |m, n, c| *c = m.several_changed(n).0);
                self.at.numbers.several = Several::default();
            }
            (What::Press, "balance") => self.open_balance(ui),
            (What::Press, "other") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose("numbers-other".into(), e.seat)),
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
                let plain = name[5..].split_once('/').map_or(&name[5..], |n| n.1);
                let of = self.numbers_of().and_then(|n| n.stats.iter().find(|s| s.name == plain));
                if let Some(per) = of.map(|s| shown(s.unit).0) {
                    self.set_number(ui, &name[5..], Some((v * per).round() as i32));
                }
            }
            (What::Press, _) if name.starts_with("back:") => self.set_number(ui, &name[5..], None),
            (What::Press, _) if name.starts_with("open:") => {
                let l = &mut self.at.numbers;
                l.open = if l.open == name[5..] { String::new() } else { name[5..].into() };
            }
            (What::Press, _) if name.starts_with("each:") => {
                (self.at.numbers.open, self.at.numbers.tribe) = (name[5..].into(), 0);
                if self.page() == "compare" {
                    self.open(ui, "numbers");
                }
            }
            (What::Press | What::More, _) if name.starts_with("about:") => self.over(ui, None, Place::Center, Over::Behind(format!("value:{}", &name[6..]))),
            (What::More, _) if name.starts_with("stat:") || name.starts_with("open:") => {
                self.over(ui, None, Place::Center, Over::Behind(format!("value:{}", &name[5..])));
            }
            _ => {}
        }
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
