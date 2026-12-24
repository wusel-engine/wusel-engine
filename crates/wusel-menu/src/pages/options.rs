// SPDX-License-Identifier: GPL-3.0-or-later

//! The options, and which key does what.

use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
    pages::named,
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

fn key(o: &Opt) -> String {
    format!("opt-{}", o.key.replace('_', "-"))
}

impl Menu {
    // ---- one option ----

    pub(crate) fn preset_name(&self, p: &Preset) -> String {
        if p.built_in { self.t(&format!("preset-{}", p.id)) } else { p.name.clone() }
    }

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

    /// The preset to change: a built-in one becomes a copy that belongs to the
    /// player.
    pub(crate) fn own_preset(&mut self, ui: &mut Ui) -> Option<usize> {
        if self.world.preset_fixed.is_some() {
            return None;
        }
        let now = self.world.presets.get(self.world.preset)?;
        if !now.built_in {
            return Some(self.world.preset);
        }
        let name = self.tw("preset-own", &[("name", &self.preset_name(now))]);
        let n = self.copy_preset(self.world.preset, &name);
        let (id, name) = (self.world.presets[n].id.clone(), self.world.presets[n].name.clone());
        // nobody can use what is not saved yet
        self.save_preset(n);
        self.world.preset = n;
        self.out(Out::UsePreset(id));
        ui.notify(&self.tw("preset-now-own", &[("name", &name)]), 4.0);
        Some(n)
    }

    pub(crate) fn save_preset(&mut self, n: usize) {
        let p = Box::new(self.world.presets[n].clone());
        // of the same preset only the newest counts, in the place of the older one: somebody may use it by then
        match self.out.iter_mut().find_map(|o| if let Out::SavePreset(q) = o { (q.id == p.id).then_some(q) } else { None }) {
            Some(old) => *old = p,
            None => self.out(Out::SavePreset(p)),
        }
        if n == self.world.preset {
            self.set_rules();
        }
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
        self.world.presets[p].values.insert(key.into(), value);
        self.save_preset(p);
    }

    /// Back to what the preset is based on; `*`: everything.
    pub(crate) fn reset_option(&mut self, key: &str) {
        let n = self.world.preset;
        let Some(p) = self.world.presets.get_mut(n).filter(|p| !p.built_in) else { return };
        for o in self.world.options.iter().filter(|o| key == "*" || o.key == key) {
            if let Some(all) = o.presets {
                p.values.insert(o.key.clone(), all[p.base.min(2)]);
            }
        }
        self.save_preset(n);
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

    pub(crate) fn preset_pick(&self) -> Pick {
        let names = self.world.presets.iter().map(|p| self.preset_name(p)).collect();
        let pick = self.pick("preset", "preset-word", names, self.world.preset);
        match (&self.world.preset_fixed, self.world.presets.get(self.world.preset)) {
            (Some(why), _) => Pick { help: why.as_str().into(), names: vec![pick.names[pick.at].clone()], at: 0, ..pick },
            (_, Some(p)) => Pick { help: self.preset_text(p).into(), ..pick },
            _ => pick,
        }
    }

    pub(crate) fn options(&self) -> Page {
        let o = &self.at.options;
        let mut p = Page::new("options", "options", &self.t("options"));
        let all = self.categories();
        let at = all.iter().position(|c| *c == o.category).unwrap_or(0);
        let mut entries = Vec::new();
        for (n, c) in all.iter().enumerate() {
            // a search goes through everything
            if o.text.trim().is_empty() && n != at {
                continue;
            }
            let title = self.theirs(c);
            let shown = |x: &&Opt| {
                x.category == **c && self.fits_game(x, &o.game) && Menu::fits(&o.text, &[&self.option_name(x), &self.option_help(x), &title])
            };
            let of: Vec<Entry> = self.world.options.iter().filter(shown).map(|x| self.option_entry(x, self.option_value(x))).collect();
            if !of.is_empty() && !o.text.trim().is_empty() {
                entries.push(Entry::new(self.id(&format!("head:{c}")), &title, "", Value::Head));
            }
            entries.extend(of);
        }
        if entries.is_empty() {
            p = p.with("story", self.empty("no-hits", "no-hits-text"));
        } else {
            p = p.with("main", Body::Options(entries.into()));
        }
        if o.text.trim().is_empty() && all.len() > 1 {
            let names = all.iter().map(|c| self.theirs(c)).collect();
            p = p.with("tabs", Body::Pick(Pick { tabs: true, ..self.pick("category", "", names, at) }));
        }
        p = p.with("search", self.search("search", &o.text, "search"));
        if !self.world.presets.is_empty() {
            p = p.with("preset", Body::Pick(self.preset_pick()));
        }
        let (game, tags) = self.option_games();
        if tags.len() > 2 {
            p = p.with("game", Body::Pick(game));
        }
        let mut more = vec![self.small("presets", "presets", None)];
        if !self.world.numbers.is_empty() {
            more.push(self.small("numbers", "numbers", None));
        }
        more.push(self.small("controls", "controls", Some(Sign::Keyboard)));
        more.push(self.small("files", "files", None));
        if !self.world.news.is_empty() {
            more.push(self.small("news", "news-all", None));
        }
        if self.world.presets.get(self.world.preset).is_some_and(|p| !p.built_in) && self.world.preset_fixed.is_none() {
            more.push(self.small("reset", "reset-options", None));
        }
        for (player, name) in &self.world.may_give_up {
            let button = self.small(&format!("give-up:{player}"), "give-up", None);
            // (several share the screen)
            let text = format!("{}: {name}", button.name);
            more.push(if self.world.may_give_up.len() > 1 { named(button, &text) } else { button });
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
            (What::Choose(n), "preset") => self.use_preset(*n),
            (What::Text(t), "search") => self.at.options.text = t.clone(),
            (What::Press, "reset") => {
                let q = self.question("reset-options", "ask-reset-options", &["no", "reset"]);
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Option("*".into())));
            }
            (What::Press, _) if name.starts_with("give-up:") => {
                if let Ok(player) = name["give-up:".len()..].parse() {
                    self.ask_give_up(ui, player);
                }
            }
            (What::More, _) if name.starts_with("opt:") => self.explain_option(ui, &name[4..]),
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
            let of: Vec<Entry> =
                w.controls.iter().filter(|x| x.group == **g && (c.pad || !x.only_pad) && Menu::fits(&c.text, &[&x.name, &title])).map(|x| self.control_entry(x)).collect();
            if finding && !of.is_empty() {
                entries.push(Entry::new(self.id(&format!("head:{n}")), &title, "", Value::Head));
            }
            entries.extend(of);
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
        let act = vec![self.small("reset", "reset-keys", None)];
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
