// SPDX-License-Identifier: GPL-3.0-or-later

//! The options, and which key does what. First the few things most people come for (`options`), then
//! all of them, one part after the other (`advanced`).

use crate::{
    menu::{EXPERIMENTS, Menu, Over, Question, Then},
    out::Out,
    world::*,
};
use super::TAGS;
use std::rc::Rc;
use wusel_input::action::Action;
use wusel_match::{GameId, setup::{Setup, Tribe}};
use wusel_ui::{
    node::{Id, Sign},
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Options {
    /// Text key, or [`CHANGED`]; empty: the first.
    pub category: String,
    /// `s2`; empty: options of all games. `None`: nobody has chosen, see [`Menu::option_game`].
    pub game: Option<String>,
    pub text: String,
    /// Which of [`World::topics`](crate::world::World::topics) is open; empty: the first.
    pub topic: String,
}

/// Among the categories: what the preset makes different …
const CHANGED: &str = "changed";
/// … and, while somebody searches, what was found.
const FOUND: &str = "found";
/// What the list says then if it is empty, and what the strip at the lower edge does.
const NO_HITS: (&str, &str) = ("no-hits", "options-no-hits-text");
/// The topic that has its button beside the keys.
const STEERING: &str = "steering";

#[derive(Default)]
pub struct Controls {
    pub group: usize,
    pub text: String,
    /// Buttons of a controller instead of keys.
    pub pad: bool,
}

/// The category that has what belongs to no option.
const GENERAL: &str = "optcat-general";

fn key(o: &Opt) -> String {
    format!("opt-{}", o.key.replace('_', "-"))
}

/// It works, but is still being tried out.
fn is_trial(o: &Opt) -> bool {
    wusel_options::EXPERIMENTAL.contains(&&*o.key)
}

impl Menu {
    // ---- one option ----

    pub(crate) fn fits_game(&self, o: &Opt, game: &str) -> bool {
        game.is_empty() || o.games.is_empty() || o.games.iter().any(|g| tag(*g) == game)
    }

    /// Whether somebody wants to see what is still being tried out.
    pub(crate) fn experiments(&self) -> bool {
        self.switched("experimental").unwrap_or(true)
    }

    /// Something that is still being tried out, and nobody has asked for that.
    pub(crate) fn left_out(&self, o: &Opt) -> bool {
        is_trial(o) && !self.experiments()
    }

    /// People to play that nobody is offered now.
    pub(crate) fn hides_tribes(&self, s: &Setup) -> bool {
        let of = |o: &Opt| self.left_out(o) && self.fits_game(o, tag(s.rules()));
        self.world.host() && !s.campaign && self.world.options.iter().any(of)
    }

    /// Whether to show it: said in a few words, with what that means.
    pub(crate) fn ask_experiments(&mut self, ui: &mut Ui, page: Id) {
        if let Some(sheet) = self.sheets.iter().find(|s| s.id == page).map(|s| s.id) {
            self.close(ui, sheet);
        }
        let Some(o) = self.world.options.iter().find(|o| o.key == "experimental") else { return };
        let (title, text) = (self.option_name(o), self.option_help(o, 0));
        let q = Question { title, text, ..self.question("", "", &["back", "experimental-on"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Experiments));
    }

    /// Somebody wants to see it. Who asked for that beside a match has it there at once, whatever
    /// their preset says.
    pub(crate) fn show_experiments(&mut self, ui: &mut Ui) {
        self.set_option(ui, "experimental", 1);
        if self.plan_now().is_none() {
            return;
        }
        let game = self.world.setup.as_ref().map_or("", |s| tag(s.rules()));
        let keys: Vec<String> = self.world.options.iter().filter(|o| is_trial(o) && self.fits_game(o, game)).map(|o| o.key.clone()).collect();
        keys.iter().for_each(|k| self.option_of_match(k, &What::Switch(true)));
    }

    /// A switch that decides what these options mean: a match that is being arranged goes by it, too.
    fn match_follows(&mut self, which: impl Fn(&Opt) -> bool) {
        if self.plan_now().is_none() {
            return;
        }
        let Some(p) = self.world.presets.get(self.world.preset) else { return };
        let new: Vec<(String, bool)> = self.world.options.iter().filter(|o| which(o)).map(|o| (o.key.clone(), self.usual_rule(p, o) != 0)).collect();
        new.iter().for_each(|(k, on)| self.option_of_match(k, &What::Switch(*on)));
    }

    /// What counts now.
    pub(crate) fn option_value(&self, o: &Opt) -> i32 {
        let preset = self.world.presets.get(self.world.preset).filter(|_| o.presets.is_some());
        preset.map_or(o.value, |p| p.value(o))
    }

    /// A value in words.
    pub(crate) fn value_name(&self, o: &Opt, v: i32) -> String {
        match &o.kind {
            OptKind::Switch => self.t(if v != 0 { "on" } else { "off" }),
            OptKind::Choice(all) => all.get(v.max(0) as usize).map_or(String::new(), |c| self.text(&c.text)),
            OptKind::Amount { unit, .. } => format!("{v}{unit}"),
        }
    }

    pub(crate) fn option_name(&self, o: &Opt) -> String {
        self.theirs(&key(o))
    }

    /// What a value of a choice does, if there is more to say about each of them.
    fn value_help(&self, o: &Opt, value: i32, more: bool) -> Option<String> {
        let OptKind::Choice(all) = &o.kind else { return None };
        let Text::Key(k) = &all.get(usize::try_from(value).ok()?)?.text else { return None };
        let help = self.maybe(&format!("{k}-help"))?;
        Some(match self.maybe(&format!("{k}-more")).filter(|_| more) {
            Some(more) => format!("{help} {more}"),
            None => help,
        })
    }

    /// What it does with this value, in one or two sentences. Everything else is in
    /// [`option_details`](Self::option_details).
    pub(crate) fn option_help(&self, o: &Opt, value: i32) -> String {
        if let Some(why) = &o.off {
            return why.clone();
        }
        let does = self.value_help(o, value, false).unwrap_or_else(|| self.theirs(&format!("{}-desc", key(o))));
        if o.restart { format!("{does} {}", self.t("needs-restart")) } else { does }
    }

    /// All there is to say about it, line by line: also what each of its values does, which games have it,
    /// and what the three built-in presets say.
    fn option_details(&self, o: &Opt) -> String {
        let mut all: Vec<String> = o.off.iter().cloned().collect();
        all.push(self.theirs(&format!("{}-desc", key(o))));
        all.extend(self.maybe(&format!("{}-more", key(o))));
        if o.restart {
            all.push(self.t("needs-restart"));
        }
        let values = if let OptKind::Choice(c) = &o.kind { c.len() } else { 0 };
        all.extend((0..values as i32).filter_map(|v| Some(format!("{}: {}", self.value_name(o, v), self.value_help(o, v, true)?))));
        if !o.games.is_empty() && o.games.len() < TAGS.len() {
            let games: Vec<String> = o.games.iter().map(|g| self.t(&format!("game-{}", tag(*g)))).collect();
            all.push(format!("{}: {}", self.t("options-game"), games.join(", ")));
        }
        if let Some(p) = o.presets {
            let names = ["preset-vanilla", "preset-vanilla-plus", "preset-recommended"];
            let of: Vec<String> = names.iter().zip(p).map(|(n, v)| format!("{}: {}", self.t(n), self.value_name(o, v))).collect();
            all.push(of.join(" · "));
        }
        all.join("\n\n")
    }

    pub(crate) fn option_entry(&self, o: &Opt, value: i32) -> Entry {
        let control = match &o.kind {
            // (nothing to choose between yet)
            _ if o.lacks.is_some() => Value::Press(self.t("get-here").into()),
            // (a list with pictures opens)
            OptKind::Choice(_) if !o.peoples.is_empty() => Value::Press(self.value_name(o, value).into()),
            OptKind::Switch => Value::Switch(value != 0),
            OptKind::Choice(all) => Value::Choice { names: all.iter().map(|c| self.text(&c.text).into()).collect(), at: value.max(0) as usize },
            OptKind::Amount { from, to, step, unit } => {
                Value::Slider { v: value as f32, from: *from as f32, to: *to as f32, step: (*step).max(1) as f32, unit: unit.as_str().into() }
            }
        };
        let base = self.world.presets.get(self.world.preset).map_or(2, |p| p.base);
        let fixed = o.presets.is_some() && self.world.preset_fixed.is_some();
        Entry {
            changed: o.presets.is_some_and(|p| p[base.min(2)] != value),
            off: o.off.is_some() || fixed,
            mark: is_trial(o).then(|| (Sign::Trial, self.t("experimental").into())),
            ..Entry::new(self.id(&format!("opt:{}", o.key)), &self.option_name(o), &self.option_help(o, value), control)
        }
    }

    /// The source with what this option needs, if it is not here.
    fn lacking(&self, name: &str) -> Option<String> {
        let key = name.strip_prefix("opt:")?;
        self.world.options.iter().find(|o| o.key == key)?.lacks.clone()
    }

    /// The values of an option about peoples, with their pictures.
    pub(crate) fn people_items(&self, o: &Opt) -> Items {
        let make = |(value, people): (usize, &Option<Tribe>)| {
            let name = self.value_name(o, value as i32);
            let item = Item { rank: Rank::Small, ..Item::new(self.id(&format!("choice:{value}")), &name) };
            let Some(t) = people else { return item };
            let item = Item { badge: badge(tag(t.game)).into(), pic: self.pic(Picture::Tribe(*t)), ..item };
            if self.world.installed(tag(t.game)) { item } else { Menu::lock(Item { note: self.t("files-missing").into(), ..item }) }
        };
        let items = o.peoples.iter().enumerate().map(make).collect();
        Items { chosen: Some(self.option_value(o).max(0) as usize), ..Items::new("choice", items) }
    }

    /// The value an event asks for.
    pub(crate) fn new_value(&self, o: &Opt, what: &What) -> Option<i32> {
        let v = match what {
            What::Switch(on) => *on as i32,
            What::Choose(n) => *n as i32,
            What::Slide(v) => v.round() as i32,
            _ => return None,
        };
        Some(o.kind.limit(v))
    }

    pub(crate) fn set_option(&mut self, ui: &mut Ui, key: &str, value: i32) {
        let Some(n) = self.world.options.iter().position(|o| o.key == key) else { return };
        let o = &self.world.options[n];
        if o.off.is_some() {
            return;
        }
        if o.presets.is_none() {
            self.world.options[n].value = value;
            // (a match that is being set up goes on with more peoples to choose from; with fewer it may
            // have some that are gone)
            match key {
                "guests" if value == 0 || self.world.setup.is_none() => self.guests_changed(),
                "guests" => self.match_follows(|o| o.key == "more_tribes"),
                "experimental" => self.match_follows(is_trial),
                _ => {}
            }
            return self.out(Out::Set { key: key.into(), value });
        }
        let Some(p) = self.own_preset(ui) else { return };
        self.world.presets[p].set(&self.world.options[n], value);
        self.save_preset(p);
        // (whoever pulls a slider comes past the usual value)
        if !matches!(self.world.options[n].kind, OptKind::Amount { .. }) {
            self.tidy_preset();
        }
    }

    /// Somebody did something to the line of this option.
    pub(crate) fn turn_option(&mut self, ui: &mut Ui, key: &str, what: &What) {
        let value = self.world.options.iter().find(|o| o.key == key).and_then(|o| self.new_value(o, what));
        if let Some(v) = value {
            self.set_option(ui, key, v);
        }
    }

    /// Back to what the preset is based on; `*`: everything.
    pub(crate) fn reset_option(&mut self, key: &str) {
        let n = self.world.preset;
        let Some(p) = self.world.presets.get_mut(n).filter(|p| !p.built_in) else { return };
        for o in self.world.options.iter().filter(|o| key == "*" || o.key == key) {
            if let Some(all) = o.presets {
                p.set(o, all[p.base.min(2)]);
            }
        }
        self.save_preset(n);
        self.tidy_preset();
    }

    // ---- the pages ----

    /// The game whose options are shown: the one somebody is in, or else played last. Empty: those of
    /// all games, if somebody has asked for them.
    pub(crate) fn option_game(&self) -> &str {
        let w = &self.world;
        if let Some(g) = w.alone() {
            return tag(g);
        }
        if let Some(g) = &self.at.options.game {
            return g;
        }
        let last = || w.last_tribe.split_once('-').map(|t| t.0).filter(|t| w.installed(t));
        let newest = || w.have().into_iter().rev().min_by_key(|g| *g == GameId::Wl).map(tag);
        w.over.map(tag).or_else(last).or_else(newest).unwrap_or("")
    }

    /// The one game this menu is about; empty: all.
    fn only_game(&self) -> &'static str {
        self.world.alone().map_or("", tag)
    }

    /// The games that have options of their own here, the empty one for all of them first.
    fn option_games(&self) -> Vec<&'static str> {
        if let Some(g) = self.world.alone() {
            return vec![tag(g)];
        }
        let own = |t: &&str| self.world.installed(t) && self.world.options.iter().any(|o| o.games.iter().any(|g| tag(*g) == *t));
        std::iter::once("").chain(TAGS.into_iter().filter(own)).collect()
    }

    fn game_name(&self, tag: &str) -> String {
        if tag.is_empty() { self.t("options-all-games") } else { self.t(&format!("game-{tag}")) }
    }

    /// The list behind the line with the game.
    pub(crate) fn option_game_items(&self) -> Items {
        let games = self.option_games();
        let item = |(n, t): (usize, &&str)| Item { rank: Rank::Small, badge: badge(t).into(), ..Item::new(self.id(&format!("choice:{n}")), &self.game_name(t)) };
        let items = games.iter().enumerate().map(item).collect();
        Items { chosen: games.iter().position(|t| *t == self.option_game()), ..Items::new("choice", items) }
    }

    fn preset_changes(&self) -> bool {
        self.world.presets.get(self.world.preset).is_some_and(|p| !p.built_in && (!p.values.is_empty() || !p.numbers.is_empty()))
    }

    /// The parts of the page `advanced`.
    fn categories(&self) -> Vec<&str> {
        let mut all: Vec<&str> = Vec::new();
        for o in self.world.options.iter().filter(|o| self.fits_game(o, self.option_game())) {
            if !all.contains(&o.category.as_str()) {
                all.push(&o.category);
            }
        }
        // (one after the other, so that the row does not get longer while somebody types)
        if self.finding() {
            all.push(FOUND);
        } else if self.preset_changes() || self.at.options.category == CHANGED {
            all.push(CHANGED);
        }
        all
    }

    fn finding(&self) -> bool {
        !self.at.options.text.trim().is_empty()
    }

    fn category(&self) -> &str {
        let all = self.categories();
        let at = if self.finding() { FOUND } else { self.at.options.category.as_str() };
        all.iter().find(|c| **c == at).or(all.first()).copied().unwrap_or("")
    }

    fn head(&self, name: &str, title: &str) -> Entry {
        Entry::new(self.id(&format!("head:{name}")), title, "", Value::Head)
    }

    /// Options under the names of their categories.
    fn under_heads<'a>(&self, shown: impl Iterator<Item = &'a Opt>, more: impl Fn(&Opt, &mut Vec<Entry>)) -> Vec<Entry> {
        let mut heads: Vec<(&str, Vec<Entry>)> = Vec::new();
        for o in shown {
            let n = heads.iter().position(|h| h.0 == o.category).unwrap_or_else(|| {
                heads.push((&o.category, Vec::new()));
                heads.len() - 1
            });
            heads[n].1.push(self.option_entry(o, self.option_value(o)));
            more(o, &mut heads[n].1);
        }
        let with_head = |(c, all): (&str, Vec<Entry>)| std::iter::once(self.head(c, &self.theirs(c))).chain(all).collect::<Vec<_>>();
        heads.into_iter().flat_map(with_head).collect()
    }

    /// No options that a preset has a value for, but where people look for them: among the general
    /// ones, at the end.
    fn where_it_lives(&self) -> Vec<Entry> {
        let install = || Entry::new(self.id("install"), &self.t("install"), &self.t("setup-install-desc"), Value::Press(self.t("install-do").into()));
        let k = &self.world.keeping;
        // (on a phone there is nothing beside the program)
        let beside = (k.is_beside || !k.beside.is_empty()).then(|| self.keep_beside());
        let edition = || Entry::new(self.id("edition"), &self.t("edition"), &self.t("own-all-desc"), Value::Press(self.t("edition-open").into()));
        k.can_install.then(install).into_iter().chain(beside).chain(self.world.edition.is_some().then(edition)).collect()
    }

    fn keep_beside(&self) -> Entry {
        let k = &self.world.keeping;
        let folder = |key: &str, folder: &str| self.tw(key, &[("folder", folder)]);
        let help = match &k.off {
            _ if k.is_beside => folder("beside-is", &k.here),
            Some(why) => format!("{why} {}", folder("beside-here", &k.here)),
            None => format!("{} {}", self.t("beside-desc"), folder("beside-here", &k.here)),
        };
        let value = match k.progress {
            _ if k.is_beside => Value::Switch(true),
            Some(p) => Value::Press(format!("{:.0} %", p * 100.0).into()),
            None => Value::Press(self.t("beside-do").into()),
        };
        let off = k.is_beside || k.off.is_some() || k.progress.is_some();
        Entry { off, ..Entry::new(self.id("keep-beside"), &self.t("beside"), &help, value) }
    }

    /// Options under the names of the games that have them; those of all games stand first, without.
    fn by_games<'a>(&self, shown: impl Iterator<Item = &'a Opt>, title: impl Fn(&Opt, &str) -> String) -> Vec<Entry> {
        let mut heads: Vec<(String, Vec<Entry>)> = Vec::new();
        for o in shown {
            let title = title(o, &if o.games.len() < TAGS.len() { Menu::badges(&o.games) } else { String::new() });
            let n = heads.iter().position(|h| h.0 == title).unwrap_or_else(|| {
                heads.push((title, Vec::new()));
                heads.len() - 1
            });
            heads[n].1.push(self.option_entry(o, self.option_value(o)));
        }
        heads.sort_by_key(|h| !h.0.is_empty());
        let mut all = Vec::new();
        for (title, of) in heads {
            if !title.is_empty() {
                all.push(self.head(&title, &title));
            }
            all.extend(of);
        }
        all
    }

    /// Everything a search finds, whatever is shown otherwise, and where it is: the category, and the
    /// games if only another one than the chosen has it.
    fn found_options(&self) -> Vec<Entry> {
        let text = &self.at.options.text;
        let hit = |x: &&Opt| {
            // the words people look for it with, where its name has none of them
            let words = self.maybe(&format!("{}-words", key(x))).unwrap_or_default();
            Menu::fits(text, &[&self.option_name(x), &self.theirs(&format!("{}-desc", key(x))), &words, &self.theirs(&x.category)])
        };
        let game = self.option_game();
        let (here, there): (Vec<&Opt>, Vec<&Opt>) = self.world.options.iter().filter(|x| self.fits_game(x, self.only_game()) && !self.left_out(x)).filter(hit).partition(|x| self.fits_game(x, game));
        let mut all = self.under_heads(here.into_iter(), |_, _| {});
        let found: Vec<Entry> = self.where_it_lives().into_iter().filter(|e| Menu::fits(text, &[&e.name, &e.help, &self.theirs(GENERAL)])).collect();
        if !found.is_empty() {
            let is_head = |e: &Entry| matches!(e.value, Value::Head);
            let head = self.head(GENERAL, &self.theirs(GENERAL));
            match all.iter().position(|e| e.id == head.id) {
                Some(n) => {
                    let end = all[n + 1..].iter().position(is_head).map_or(all.len(), |k| n + 1 + k);
                    all.splice(end..end, found);
                }
                None => all.extend(std::iter::once(head).chain(found)),
            }
        }
        all.extend(self.by_games(there.into_iter(), |x, games| format!("{} ({games})", self.theirs(&x.category))));
        all.extend(self.first_day_entry().filter(|e| Menu::fits(text, &[&e.name, &e.help])));
        all
    }

    /// What the preset has made different, each with its way back.
    fn changed_options(&self) -> Vec<Entry> {
        let Some(p) = self.world.presets.get(self.world.preset) else { return Vec::new() };
        let base = self.t(&format!("preset-{}", wusel_options::BUILTIN[p.base.min(2)]));
        let usual = |o: &Opt| o.presets.map(|all| all[p.base.min(2)]);
        let fixed = self.world.preset_fixed.is_some();
        let changed = self.world.options.iter().filter(|o| self.fits_game(o, self.only_game()) && usual(o).is_some_and(|v| v != p.value(o)));
        let mut all = self.under_heads(changed, |o, of| {
            let before = self.value_name(o, usual(o).unwrap_or(0));
            let name = self.tw("option-before", &[("base", &base), ("value", &before)]);
            let back = Entry::new(self.id(&format!("undo:{}", o.key)), &name, &self.option_help(o, self.option_value(o)), Value::Press(self.t("option-back").into()));
            of.push(Entry { off: fixed || o.off.is_some(), ..back });
        });
        let of_this = |tag: &str| self.only_game().is_empty() || tag == self.only_game();
        let numbers = self.world.numbers.iter().filter(|n| of_this(&n.tag)).filter_map(|n| Some((n, p.numbers.get(&n.tag)?.0.len())));
        let mut numbers = numbers.peekable();
        if numbers.peek().is_some() {
            all.push(self.head("numbers", &self.t("numbers")));
        }
        for (n, count) in numbers {
            let name = self.tw("preset-numbers", &[("n", &count.to_string()), ("game", badge(&n.tag))]);
            all.push(Entry::new(self.id(&format!("numbers:{}", n.tag)), &name, "", Value::Press(self.t("option-show").into())));
        }
        all
    }

    /// Those of these options that are of use here: over a match only what its game has, else what any
    /// installed game has.
    fn of_use<'a>(&'a self, keys: &'a [String]) -> impl Iterator<Item = &'a Opt> {
        let have = self.world.have();
        let here = move |o: &&Opt| match self.world.over {
            Some(g) => self.fits_game(o, tag(g)),
            None if self.world.alone().is_some() => self.fits_game(o, self.only_game()),
            None => o.games.is_empty() || have.is_empty() || o.games.iter().any(|g| have.contains(g)),
        };
        keys.iter().filter_map(move |k| self.world.options.iter().find(|o| o.key == *k)).filter(here).filter(move |o| !self.left_out(o))
    }

    /// The options of a page about one thing.
    fn topic_options(&self, name: &str) -> Vec<&Opt> {
        self.world.topics.iter().find(|t| t.0 == name).map_or(Vec::new(), |t| self.of_use(&t.1).collect())
    }

    /// Language, the preset in one line, and then picture, sound and controls.
    fn short_options(&self) -> Vec<Entry> {
        let (mut all, mut preset) = (Vec::new(), self.preset_entries());
        for (part, keys) in &self.world.short {
            let mut of: Vec<Entry> = self.of_use(keys).map(|o| self.option_entry(o, self.option_value(o))).collect();
            // (what opens a page comes after what is changed here)
            for name in keys.iter().filter_map(|k| k.strip_prefix("topic:")).filter(|t| !self.topic_options(t).is_empty()) {
                let (title, help) = (self.t(&format!("topic-{name}")), self.t(&format!("topic-{name}-help")));
                of.push(Entry::new(self.id(&format!("topic:{name}")), &title, &help, Value::Press(self.t("option-show").into())));
            }
            if part == "controls" {
                let keys = Entry::new(self.id("controls"), &self.t("options-keys"), &self.t("controls-help"), Value::Press(self.t("option-show").into()));
                of.push(keys);
            }
            if !part.is_empty() {
                all.append(&mut preset);
                if !of.is_empty() {
                    all.push(self.head(part, &self.t(&format!("options-{part}"))));
                }
            }
            all.append(&mut of);
        }
        all.append(&mut preset);
        all
    }

    /// The preset, and while it is a built-in one with changes the way back.
    fn preset_entries(&self) -> Vec<Entry> {
        let Some(p) = self.world.presets.get(self.world.preset) else { return Vec::new() };
        let help = self.world.preset_fixed.clone().unwrap_or_else(|| self.t("options-preset-help"));
        let line = Entry::new(self.id("preset"), &self.t("preset-word"), &help, Value::Press(self.short_name(p).into()));
        let back = self.back_to(p).map(|name| Entry::new(self.id("reset"), &name, &self.t("reset-to-help"), Value::Press(self.t("reset").into())));
        std::iter::once(Entry { off: self.world.preset_fixed.is_some(), ..line }).chain(back).collect()
    }

    /// "Back to Vanilla+", if this preset is that one with changes.
    fn back_to(&self, p: &Preset) -> Option<String> {
        let base = wusel_options::working(&p.id).filter(|_| self.world.preset_fixed.is_none())?;
        Some(self.tw("reset-to", &[("name", &self.t(&format!("preset-{}", wusel_options::BUILTIN[base])))]))
    }

    /// Over a running match, before all options: the ways out of it, back to the replay from which it
    /// goes on, and giving up for each player at this screen, and the page of cheats.
    /// (On small screens the buttons beside the list lie behind one with another name.)
    fn ways_out(&self) -> Vec<Entry> {
        let all = &self.world.may_give_up;
        let row = |(player, name): &(u8, String)| {
            let title = if all.len() > 1 { name.clone() } else { self.t("this-match") };
            Entry::new(self.id(&format!("give-up:{player}")), &title, &self.t("ask-give-up-text"), Value::Press(self.t("give-up").into()))
        };
        let to = |key: &str| Entry::new(self.id(key), &self.t(key), &self.t(&format!("ask-{key}")), Value::Press(self.t("back").into()));
        let cheats = (!self.world.players.is_empty())
            .then(|| Entry::new(self.id("players"), &self.t("players"), &self.t("players-help"), Value::Press(self.t("players-open").into())));
        let report = self.world.over.map(|_| Entry::new(self.id("report"), &self.t("report"), &self.t("report-help"), Value::Press(self.t("report-open").into())));
        self.world.to_replay.then(|| to("to-replay")).into_iter().chain(all.iter().map(row)).chain(cheats).chain(report).collect()
    }

    /// Help has a strip of its own at the lower edge: what stands there at first, and what has more to tell.
    pub(crate) fn told(&self, idle: &str, more: Rc<[Id]>) -> Told {
        let word = |key: &str| self.t(key).into();
        Told { idle: word(idle), more, word: word("details"), mouse: word("details-mouse"), touch: word("details-touch") }
    }

    /// What both pages have: the options, the search, and the help below. Where there are none, the
    /// list says so (`none`), and why stands below: nothing on the page moves while somebody types.
    fn options_page(&self, kind: &'static str, title: &str, mut entries: Vec<Entry>, none: (&str, &str)) -> Page {
        let mut idle = "options-idle";
        if entries.is_empty() {
            entries.push(self.head("none", &self.t(none.0)));
            idle = none.1;
        }
        let more = entries.iter().map(|e| e.id).filter(|id| self.name_of(*id).starts_with("opt:")).collect();
        let first = entries.iter().find(|e| !matches!(e.value, Value::Head)).map(|e| e.id).unwrap_or_default();
        Page { told: Some(self.told(idle, more)), ..Page::new(kind, kind, &self.t(title)) }
            .with("main", Body::Options(entries.into()))
            .with("search", self.search("search", &self.at.options.text, "options-search"))
            .hint(Action::Search, &self.t("search"))
            .first(first)
    }

    /// Reports that are not sent yet: somebody may think better of it.
    fn kept_reports(&self) -> Option<Entry> {
        let n = self.world.report.waiting.len();
        let title = Menu::line(&[&self.t("report-waiting"), &n.to_string()]);
        (n > 0).then(|| Entry::new(self.id("report-waiting"), &title, &self.t("report-waiting-help"), Value::Press(self.t("players-open").into())))
    }

    pub(crate) fn options(&self) -> Page {
        let entries = match self.finding() {
            true => self.found_options(),
            false => self.ways_out().into_iter().chain(self.short_options()).chain(self.kept_reports()).collect(),
        };
        let p = self.options_page("options", "options-few", entries, NO_HITS);
        let p = p.note(&self.world.over.map_or(String::new(), |g| self.game_name(tag(g))));
        p.with("more", self.small_items("options-more", vec![self.small("advanced", "options-everything", Some(Sign::Gear))]))
    }

    /// A few options that belong together.
    pub(crate) fn topic(&self) -> Page {
        let of = |t: &&(String, Vec<String>)| t.0 == self.at.options.topic;
        let name = self.world.topics.iter().find(of).or(self.world.topics.first()).map_or("", |t| t.0.as_str());
        let entries = if self.finding() {
            self.found_options()
        } else {
            // whose they are, unless all of them have the same games
            let all = self.topic_options(name);
            let alike = self.world.over.is_some() || self.world.have().len() == 1 || all.windows(2).all(|w| w[0].games == w[1].games);
            self.by_games(all.into_iter(), |_, games| if alike { String::new() } else { games.into() })
        };
        let title = if name.is_empty() { "options-few".into() } else { format!("topic-{name}") };
        self.options_page("topic", &title, entries, NO_HITS)
    }

    pub(crate) fn open_topic(&mut self, ui: &mut Ui, name: &str) {
        self.at.options.text.clear();
        self.at.options.topic = name.into();
        self.open(ui, "topic");
    }

    /// All options of a game, one part after the other.
    pub(crate) fn advanced(&self) -> Page {
        let (game, category, categories) = (self.option_game(), self.category(), self.categories());
        let entries = match category {
            FOUND => self.found_options(),
            CHANGED => self.changed_options(),
            _ => {
                let (hidden, of): (Vec<&Opt>, Vec<&Opt>) =
                    self.world.options.iter().filter(|o| o.category == category && self.fits_game(o, game)).partition(|o| self.left_out(o));
                let mut all = Vec::new();
                let games = self.option_games();
                if games.len() > 2 {
                    let at = games.iter().position(|g| *g == game).unwrap_or(0);
                    let names = games.iter().map(|g| self.game_name(g).into()).collect();
                    all.push(Entry::new(self.id("game"), &self.t("options-game"), &self.t("options-game-help"), Value::Choice { names, at }));
                }
                all.extend(self.by_games(of.into_iter(), |_, games| if game.is_empty() { games.into() } else { String::new() }));
                if !hidden.is_empty() {
                    let show = Value::Press(self.t("option-show").into());
                    all.push(Entry { mark: Some((Sign::Trial, "".into())), ..Entry::new(self.id(EXPERIMENTS), &self.t("experimental-hidden"), "", show) });
                }
                if category == GENERAL {
                    all.extend(self.where_it_lives());
                }
                if categories.first() == Some(&category) {
                    all.extend(self.first_day_entry());
                }
                all
            }
        };
        let none = if category == CHANGED { ("options-unchanged", "options-unchanged-text") } else { NO_HITS };
        let mut p = self.options_page("advanced", "options-all", entries, none).opening("game");
        let own = self.world.presets.get(self.world.preset);
        if let Some(own) = own {
            p = p.note(&format!("{}: {}", self.t("preset-word"), self.short_name(own)));
        }
        if categories.len() > 1 {
            let name = |c: &&str| match *c {
                CHANGED => self.t("options-changed"),
                FOUND => self.t("options-found"),
                c => self.theirs(c),
            };
            let at = categories.iter().position(|c| *c == category).unwrap_or(0);
            let tabs = Pick { tabs: true, ..self.pick("category", "options-category", categories.iter().map(name).collect(), at) };
            p = p.with("tabs", Body::Pick(tabs)).opening("category");
        }
        let mut more = Vec::new();
        more.push(self.small("presets", "presets", None));
        if !self.world.numbers.is_empty() {
            more.push(self.small("numbers", "numbers", None));
        }
        more.push(self.small("sources", "sources", None));
        if !self.world.news.is_empty() {
            more.push(self.small("news", "news-all", None));
        }
        if let Some(own) = own.filter(|p| category == CHANGED && !p.built_in && self.world.preset_fixed.is_none()) {
            let reset = self.small("reset", "reset-options", Some(Sign::Undo));
            match self.back_to(own) {
                // the one thing to do about something that was only changed: it stands first
                Some(name) => more.insert(0, Item { name: name.into(), help: self.t("reset-to-help").into(), ..reset }),
                None => more.push(reset),
            }
        }
        p.with("more", self.small_items("options-more", more))
    }

    pub(crate) fn on_options(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "category") => {
                let chosen = self.categories().get(*n).filter(|c| **c != FOUND).map(|c| c.to_string());
                if let Some(c) = chosen {
                    self.at.options.text.clear();
                    self.at.options.category = c;
                }
            }
            (What::Press, "category" | "game") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Choose(n), "game") => self.at.options.game = Some(self.option_games().get(*n).copied().unwrap_or("").into()),
            (What::Press, "preset") => self.choose_preset(ui, false),
            (What::Press, "advanced") => {
                // (whatever was looked for there: here are the parts)
                self.at.options.text.clear();
                self.open(ui, "advanced");
            }
            (What::Press, _) if name.starts_with("topic:") => self.open_topic(ui, &name[6..]),
            (What::Text(t), "search") => self.at.options.text = t.clone(),
            (What::Press, "install") => self.out(Out::Install),
            (What::Press, "edition") => self.open(ui, "edition"),
            (What::Press, "report") => self.out(Out::AskReport),
            (What::Press, "report-waiting") => self.over(ui, None, Place::Center, Over::ReportWaiting),
            (What::Press, "keep-beside") => {
                let k = &self.world.keeping;
                let text = self.tw("ask-beside-text", &[("folder", &k.beside), ("old", &k.here)]);
                let q = Question { text, ..self.question("ask-beside", "", &["no", "beside-yes"]) };
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::KeepBeside])));
            }
            (What::Press, "to-replay") => {
                let q = self.question("to-replay", "ask-to-replay", &["no", "to-replay"]);
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::ToReplay])));
            }
            (What::Press, "reset") if self.changes_built_in() => self.reset_to_built_in(ui),
            (What::Press, "reset") => {
                let q = self.question("reset-options", "ask-reset-options", &["no", "reset"]);
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Option("*".into())));
            }
            (What::Press, _) if self.lacking(name).is_some() => {
                let id = self.lacking(name).unwrap_or_default();
                self.show_source(ui, &id);
            }
            (What::Press, _) if name.starts_with("give-up:") => {
                if let Ok(player) = name["give-up:".len()..].parse() {
                    self.ask_give_up(ui, player);
                }
            }
            (What::More, _) if name.starts_with("opt:") => self.explain_option(ui, &name[4..]),
            (What::Press, _) if name.starts_with("undo:") => self.reset_option(&name[5..]),
            (What::Press, _) if name.starts_with("numbers:") => self.show_changed_numbers(ui, &name[8..]),
            (What::Press, _) if self.world.options.iter().any(|o| name.strip_prefix("opt:") == Some(&o.key) && !o.peoples.is_empty()) => {
                self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat));
            }
            (w, _) if name.starts_with("opt:") => {
                self.turn_option(ui, &name[4..], w);
            }
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// Is this player sure about giving up?
    pub fn ask_give_up(&mut self, ui: &mut Ui, player: u8) {
        let Some((_, name)) = self.world.may_give_up.iter().find(|p| p.0 == player) else { return };
        let mut q = self.question("ask-give-up", "ask-give-up-text", &["no", "give-up"]);
        if self.world.may_give_up.len() > 1 {
            q.title = format!("{name}: {}", q.title);
        }
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::GiveUp(player)])));
    }

    /// All about one option, and a way back to the usual value.
    fn explain_option(&mut self, ui: &mut Ui, key: &str) {
        let Some(o) = self.world.options.iter().find(|o| o.key == key) else { return };
        let preset = self.world.presets.get(self.world.preset);
        let resets = preset.is_some_and(|p| !p.built_in && o.presets.is_some_and(|all| all[p.base.min(2)] != p.value(o)));
        let answers: &[&str] = if resets { &["close", "reset"] } else { &["close"] };
        let q = Question { title: self.option_name(o), text: self.option_details(o), ..self.question("", "", answers) };
        let then = Then::Option(key.into());
        self.over(ui, None, Place::Center, Over::Ask(q, then));
    }

    // ---- keys ----

    pub(crate) fn control_groups(&self) -> Vec<&str> {
        let mut all: Vec<&str> = Vec::new();
        for c in &self.world.controls {
            if !all.contains(&c.group.as_str()) {
                all.push(&c.group);
            }
        }
        all
    }

    pub(crate) fn controls(&self) -> Page {
        let (c, w) = (&self.at.controls, &self.world);
        let mut p = Page::new("controls", "controls", &self.t("controls"));
        if w.controls.is_empty() {
            return p.with("story", self.empty("controls-none", "controls-none-text"));
        }
        let groups = self.control_groups();
        let at = c.group.min(groups.len().saturating_sub(1));
        let finding = !c.text.trim().is_empty();
        let mut entries = Vec::new();
        for (n, g) in groups.iter().enumerate().filter(|(n, _)| finding || *n == at) {
            let title = self.theirs(g);
            // (whoever searches finds a key of all games once, unless it is another one here)
            let fits = |x: &&Control| {
                x.group == **g && (c.pad || !x.only_pad) && !(finding && x.common && !x.changed) && Menu::fits(&c.text, &[&x.name, &title])
            };
            let (common, own): (Vec<&Control>, Vec<&Control>) = w.controls.iter().filter(fits).partition(|x| x.common && !finding);
            if finding && !own.is_empty() {
                entries.push(Entry::new(self.id(&format!("head:{n}")), &title, "", Value::Head));
            }
            entries.extend(own.into_iter().map(|x| self.control_entry(x)));
            if !common.is_empty() {
                entries.push(Entry::new(self.id("head:common"), &self.t("key-common"), "", Value::Head));
                entries.extend(common.into_iter().map(|x| self.control_entry(x)));
            }
        }
        let keys: Rc<[Id]> = entries.iter().filter(|e| !matches!(e.value, Value::Head)).map(|e| e.id).collect();
        p.first = keys.first().copied().unwrap_or_default();
        p.told = Some(self.told(if entries.is_empty() { NO_HITS.1 } else { "key-help" }, keys));
        if entries.is_empty() {
            entries.push(self.head("none", &self.t(NO_HITS.0)));
        }
        p = p.with("main", Body::Options(entries.into()));
        if groups.len() > 1 {
            let mut names: Vec<String> = groups.iter().map(|g| self.theirs(g)).collect();
            if finding {
                names.push(self.t("options-found"));
            }
            let at = if finding { groups.len() } else { at };
            p = p.with("tabs", Body::Pick(Pick { tabs: true, ..self.pick("group", "", names, at) })).opening("group");
        }
        let names = vec![self.t("keyboard"), self.t("controller")];
        let mut act = vec![self.small("reset", "reset-keys", None)];
        if w.other_keys && !finding {
            act.push(self.small("take-keys", "import-keys", None));
        }
        // everything else about steering: the edge of the screen, the controller, the finger
        if !self.topic_options(STEERING).is_empty() {
            act.push(self.small("topic:steering", "topic-steering", Some(Sign::Gear)));
        }
        p.with("device", Body::Pick(self.pick("device", "", names, c.pad as usize)))
            .with("search", self.search("search", &c.text, "search"))
            .with("act", Body::Items(Items::new("controls-act", act)))
            .hint(Action::Confirm, &self.t("hint-bind"))
    }

    fn control_entry(&self, c: &Control) -> Entry {
        let pad = self.at.controls.pad;
        let chords = if pad { &c.buttons } else { &c.keys };
        let waiting = (self.world.listening.as_deref() == Some(c.id.as_str())).then(|| self.t(if pad { "press-button" } else { "press-key" }).into());
        let help = match &c.clash {
            Some(with) => self.tw("key-clash", &[("with", with)]),
            None => self.t("key-help"),
        };
        let help = match &c.others {
            Some(games) => format!("{} {help}", self.tw("key-other", &[("games", games)])),
            None => help.to_string(),
        };
        let mut name = c.name.clone();
        if c.clash.is_some() {
            name = format!("{name} (!)");
        }
        let value = Value::Keys { chords: chords.clone(), pad: self.world.pad, waiting };
        Entry { changed: c.changed, ..Entry::new(self.id(&format!("key:{}", c.id)), &name, &help, value) }
    }

    pub(crate) fn on_controls(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "group") if *n < self.control_groups().len() => {
                self.at.controls.text.clear();
                self.at.controls.group = *n;
            }
            (What::Press, "group") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Choose(n), "device") => self.at.controls.pad = *n == 1,
            (What::Text(t), "search") => self.at.controls.text = t.clone(),
            (What::Press, "topic:steering") => self.open_topic(ui, STEERING),
            (What::Press, "reset") => {
                let group = self.control_groups().get(self.at.controls.group).map(|g| g.to_string());
                let title = group.as_deref().map_or(String::new(), |g| self.theirs(g));
                let q = Question { text: self.tw("ask-reset-keys", &[("name", &title)]), ..self.question("reset-keys", "", &["no", "reset"]) };
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::ResetKeys(group)])));
            }
            (What::Press, "take-keys") => {
                let q = self.question("take-keys", "ask-take-keys", &["no", "take-over"]);
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::TakeKeys])));
            }
            (What::Press, _) if name.starts_with("key:") => {
                let id = name[4..].to_string();
                self.world.listening = Some(id.clone());
                self.out(Out::Listen { id, pad: self.at.controls.pad });
            }
            (What::More, _) if name.starts_with("key:") => {
                let Some(c) = self.world.controls.iter().find(|c| c.id == name[4..]) else { return };
                let text = c.clash.as_ref().map_or(String::new(), |with| self.tw("key-clash", &[("with", with)]));
                let q = Question { title: c.name.clone(), text, ..self.question("", "", &["close", "reset", "unbind"]) };
                let then = Then::Control(c.id.clone());
                self.over(ui, None, Place::Center, Over::Ask(q, then));
            }
            _ => {}
        }
    }
}
