// SPDX-License-Identifier: GPL-3.0-or-later

//! The options, and which key does what.

use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
    world::*,
};
use wusel_input::action::Action;
use wusel_match::setup::Tribe;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Options {
    /// Text key; empty: the first.
    pub category: String,
    /// `s2`; empty: options of all games.
    pub game: String,
    pub text: String,
}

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

impl Menu {
    // ---- one option ----

    pub(crate) fn fits_game(&self, o: &Opt, game: &str) -> bool {
        game.is_empty() || o.games.is_empty() || o.games.iter().any(|g| tag(*g) == game)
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

    /// What it does, and what the three built-in presets say.
    pub(crate) fn option_help(&self, o: &Opt) -> String {
        let mut help = vec![self.theirs(&format!("{}-desc", key(o)))];
        if let Some(why) = &o.off {
            help.insert(0, why.clone());
        }
        if o.restart {
            help.push(self.t("needs-restart"));
        }
        if let Some(p) = o.presets {
            let names = ["preset-vanilla", "preset-vanilla-plus", "preset-recommended"];
            let all: Vec<String> = names.iter().zip(p).map(|(n, v)| format!("{}: {}", self.t(n), self.value_name(o, v))).collect();
            help.push(format!("({})", all.join(" · ")));
        }
        help.join(" ")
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
        // (some choices have more to say about each of them)
        let about = match &o.kind {
            OptKind::Choice(all) => all.get(value.max(0) as usize).and_then(|c| match &c.text {
                Text::Key(k) => self.maybe(&format!("{k}-help")),
                Text::Is(_) => None,
            }),
            _ => None,
        };
        let help = [about, Some(self.option_help(o))].into_iter().flatten().collect::<Vec<_>>().join(" ");
        let base = self.world.presets.get(self.world.preset).map_or(2, |p| p.base);
        let fixed = o.presets.is_some() && self.world.preset_fixed.is_some();
        Entry {
            changed: o.presets.is_some_and(|p| p[base.min(2)] != value),
            off: o.off.is_some() || fixed,
            ..Entry::new(self.id(&format!("opt:{}", o.key)), &self.option_name(o), &help, control)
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

    // ---- the page ----

    fn categories(&self) -> Vec<&str> {
        let mut all: Vec<&str> = Vec::new();
        for o in self.world.options.iter().filter(|o| self.fits_game(o, &self.at.options.game)) {
            if !all.contains(&o.category.as_str()) {
                all.push(&o.category);
            }
        }
        all
    }

    fn option_games(&self) -> (Pick, Vec<&'static str>) {
        let there = |t: &str| self.world.installed(t) && self.world.options.iter().any(|o| o.games.iter().any(|g| tag(*g) == t));
        let (pick, tags) = self.game_tabs(&self.at.options.game, there);
        (Pick { tabs: false, name: self.t("options-game").into(), ..pick }, tags)
    }

    /// The views there are, and which one is shown.
    fn views(&self) -> (Vec<&'static str>, &'static str) {
        let everyday = self.world.options.iter().any(|o| self.world.everyday.contains(&o.key));
        let all: Vec<&str> = VIEWS.into_iter().filter(|v| *v != "everyday" || everyday).collect();
        let at = all.iter().find(|v| **v == self.world.options_view).or(all.first()).copied().unwrap_or("everything");
        (all, at)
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
        self.world.keeping.can_install.then(install).into_iter().chain([self.keep_beside()]).collect()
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

    /// Everything a search finds, whatever is shown otherwise, and where it is: the category, and the
    /// games if only another one than the chosen has it.
    fn found_options(&self) -> Vec<Entry> {
        let o = &self.at.options;
        let game = if self.views().1 == "everything" { o.game.as_str() } else { "" };
        let hit = |x: &&Opt| Menu::fits(&o.text, &[&self.option_name(x), &self.option_help(x), &self.theirs(&x.category)]);
        let (here, there): (Vec<&Opt>, Vec<&Opt>) = self.world.options.iter().filter(hit).partition(|x| self.fits_game(x, game));
        let mut all = self.under_heads(here.into_iter(), |_, _| {});
        let found: Vec<Entry> = self.where_it_lives().into_iter().filter(|e| Menu::fits(&o.text, &[&e.name, &e.help, &self.theirs(GENERAL)])).collect();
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
        let mut heads: Vec<(String, &str, Vec<Entry>)> = Vec::new();
        for x in there {
            let games = Menu::badges(&x.games);
            let n = heads.iter().position(|h| h.0 == games && h.1 == x.category).unwrap_or_else(|| {
                heads.push((games, &x.category, Vec::new()));
                heads.len() - 1
            });
            heads[n].2.push(self.option_entry(x, self.option_value(x)));
        }
        for (games, c, of) in heads {
            all.push(self.head(&format!("{c}:{games}"), &format!("{} ({games})", self.theirs(c))));
            all.extend(of);
        }
        all
    }

    /// What the preset has made different, each with its way back.
    fn changed_options(&self) -> Vec<Entry> {
        let Some(p) = self.world.presets.get(self.world.preset) else { return Vec::new() };
        let base = self.t(&format!("preset-{}", wusel_options::BUILTIN[p.base.min(2)]));
        let usual = |o: &Opt| o.presets.map(|all| all[p.base.min(2)]);
        let fixed = self.world.preset_fixed.is_some();
        let changed = self.world.options.iter().filter(|o| usual(o).is_some_and(|v| v != p.value(o)));
        let mut all = self.under_heads(changed, |o, of| {
            let before = self.value_name(o, usual(o).unwrap_or(0));
            let name = self.tw("option-before", &[("base", &base), ("value", &before)]);
            let back = Entry::new(self.id(&format!("undo:{}", o.key)), &name, &self.option_help(o), Value::Press(self.t("option-back").into()));
            of.push(Entry { off: fixed || o.off.is_some(), ..back });
        });
        let numbers = self.world.numbers.iter().filter_map(|n| Some((n, p.numbers.get(&n.tag)?.0.len())));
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

    pub(crate) fn options(&self) -> Page {
        let o = &self.at.options;
        let mut p = Page::new("options", "options", &self.t("options"));
        let finding = !o.text.trim().is_empty();
        let (views, view) = self.views();
        let categories = self.categories();
        let at = categories.iter().position(|c| *c == o.category).unwrap_or(0);
        let entries = match view {
            _ if finding => self.found_options(),
            "everyday" => self.under_heads(self.world.options.iter().filter(|x| self.world.everyday.contains(&x.key)), |_, _| {}),
            "changed" => self.changed_options(),
            _ => {
                let here = |x: &&Opt| categories.get(at) == Some(&x.category.as_str()) && self.fits_game(x, &o.game);
                let last = if categories.get(at) == Some(&GENERAL) { self.where_it_lives() } else { Vec::new() };
                self.world.options.iter().filter(here).map(|x| self.option_entry(x, self.option_value(x))).chain(last).collect()
            }
        };
        p = match entries.is_empty() {
            true if view == "changed" && !finding => p.with("story", self.empty("options-unchanged", "options-unchanged-text")),
            true => p.with("story", self.empty("no-hits", "no-hits-text")),
            false => p.with("main", Body::Options(entries.into())),
        };
        if views.len() > 1 {
            let names = views.iter().map(|v| self.t(&format!("options-{v}"))).collect();
            let at = views.iter().position(|v| *v == view).unwrap_or(0);
            p = p.with("tabs", Body::Pick(Pick { tabs: true, ..self.pick("view", "", names, at) }));
        }
        if view == "everything" && !finding && categories.len() > 1 {
            let names = categories.iter().map(|c| self.theirs(c)).collect();
            p = p.with("category", Body::Pick(self.pick("category", "options-category", names, at))).opening("category");
        }
        p = p.with("search", self.search("search", &o.text, "search"));
        p = self.with_preset(p);
        let (game, tags) = self.option_games();
        if tags.len() > 2 && view == "everything" {
            p = p.with("game", Body::Pick(game));
        }
        let mut more = vec![self.small("presets", "presets", None)];
        if !self.world.numbers.is_empty() {
            more.push(self.small("numbers", "numbers", None));
        }
        more.push(self.small("controls", "controls", Some(Sign::Keyboard)));
        more.push(self.small("sources", "sources", None));
        if !self.world.news.is_empty() {
            more.push(self.small("news", "news-all", None));
        }
        if let Some(own) = self.world.presets.get(self.world.preset).filter(|p| !p.built_in && self.world.preset_fixed.is_none()) {
            let reset = self.small("reset", "reset-options", None);
            more.push(match wusel_options::working(&own.id) {
                // the one thing to do about something that was only changed: it stands first
                Some(base) => {
                    let name = self.tw("reset-to", &[("name", &self.t(&format!("preset-{}", wusel_options::BUILTIN[base])))]);
                    Item { name: name.into(), sign: Some(Sign::Undo), help: self.t("reset-to-help").into(), ..reset }
                }
                None => reset,
            });
            if wusel_options::working(&own.id).is_some() {
                more.rotate_right(1);
            }
        }
        p.with("more", self.small_items("options-more", more))
            .with("help", Body::Explain(3))
            .hint(Action::Search, &self.t("search"))
            .hint(Action::Details, &self.t("hint-reset"))
    }

    pub(crate) fn on_options(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "category") => self.at.options.category = self.categories().get(*n).copied().unwrap_or("").into(),
            (What::Choose(n), "game") => {
                let (_, tags) = self.option_games();
                self.at.options.game = tags.get(*n).copied().unwrap_or("").into();
            }
            (What::Choose(n), "view") => {
                let view = self.views().0.get(*n).copied().unwrap_or("everything");
                self.world.options_view = view.into();
                self.out(Out::KeepView(view));
            }
            (What::Press, "category") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Choose(n), "preset") => self.step_preset(*n),
            (What::Press, "preset") => self.choose_preset(ui, false),
            (What::Text(t), "search") => self.at.options.text = t.clone(),
            (What::Press, "install") => self.out(Out::Install),
            (What::Press, "keep-beside") => {
                let k = &self.world.keeping;
                let text = self.tw("ask-beside-text", &[("folder", &k.beside), ("old", &k.here)]);
                let q = Question { text, ..self.question("ask-beside", "", &["no", "beside-yes"]) };
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::KeepBeside])));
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
            (What::More, _) if name.starts_with("opt:") => self.explain_option(ui, &name[4..]),
            (What::Press, _) if name.starts_with("undo:") => self.reset_option(&name[5..]),
            (What::Press, _) if name.starts_with("numbers:") => self.show_changed_numbers(ui, &name[8..]),
            (What::Press, _) if self.world.options.iter().any(|o| name.strip_prefix("opt:") == Some(&o.key) && !o.peoples.is_empty()) => {
                self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat));
            }
            (w, _) if name.starts_with("opt:") => {
                let key = &name[4..];
                let value = self.world.options.iter().find(|o| o.key == key).and_then(|o| self.new_value(o, w));
                if let Some(v) = value {
                    self.set_option(ui, key, v);
                }
            }
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// All about one option, and a way back to the usual value.
    fn explain_option(&mut self, ui: &mut Ui, key: &str) {
        let Some(o) = self.world.options.iter().find(|o| o.key == key) else { return };
        let preset = self.world.presets.get(self.world.preset);
        let resets = preset.is_some_and(|p| !p.built_in && o.presets.is_some_and(|all| all[p.base.min(2)] != p.value(o)));
        let answers: &[&str] = if resets { &["close", "reset"] } else { &["close"] };
        let q = Question { title: self.option_name(o), text: self.option_help(o), ..self.question("", "", answers) };
        let then = Then::Option(key.into());
        self.over(ui, None, Place::Center, Over::Ask(q, then));
    }

    // ---- keys ----

    fn control_groups(&self) -> Vec<&str> {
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
        if entries.is_empty() {
            p = p.with("story", self.empty("no-hits", "no-hits-text"));
        } else {
            p = p.with("main", Body::Options(entries.into()));
        }
        if !finding && groups.len() > 1 {
            let names = groups.iter().map(|g| self.theirs(g)).collect();
            p = p.with("tabs", Body::Pick(Pick { tabs: true, ..self.pick("group", "", names, at) }));
        }
        let names = vec![self.t("keyboard"), self.t("controller")];
        let mut act = vec![self.small("reset", "reset-keys", None)];
        if w.other_keys && !finding {
            act.push(self.small("take-keys", "import-keys", None));
        }
        p.with("device", Body::Pick(self.pick("device", "", names, c.pad as usize)))
            .with("search", self.search("search", &c.text, "search"))
            .with("act", Body::Items(Items::new("controls-act", act)))
            .with("help", Body::Explain(2))
            .hint(Action::Confirm, &self.t("hint-bind"))
            .hint(Action::Details, &self.t("hint-unbind"))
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
            (What::Choose(n), "group") => self.at.controls.group = *n,
            (What::Choose(n), "device") => self.at.controls.pad = *n == 1,
            (What::Text(t), "search") => self.at.controls.text = t.clone(),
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
