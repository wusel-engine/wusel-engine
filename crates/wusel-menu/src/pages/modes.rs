// SPDX-License-Identifier: GPL-3.0-or-later

//! The modes of a match: scripts that change what it is about. All that can be chosen in one list,
//! what each says about itself, and its settings once it takes part. Guests see those that do.

use crate::{menu::Menu, out::Out, words::plain, world::*};
use wusel_input::action::Action;
use wusel_match::modes::{Found, Mode};
use wusel_match::script::head::{Choice, Words, said};
use wusel_match::script::{mistakes, state::Setting};
use wusel_match::setup::Setup;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Ui, What},
};

/// The row of the map's own script: no file can have this name.
const OF_MAP: &str = "mode:/";
/// Larger ranges are typed, smaller ones have a slider.
const SLIDER: i64 = 1000;
/// Letters of a text that people write themselves.
const MOST_TYPED: usize = 60;

/// What a row is about.
enum Row<'a> {
    Map(&'a Mode),
    Taken(&'a Mode),
    There(&'a Found),
}

impl Menu {
    pub(crate) fn words_of(&self, words: &Words) -> String {
        said(words, self.world.language.tag())
    }

    pub(crate) fn name_of_mode(&self, m: &Mode) -> String {
        if m.head.name.is_empty() { m.id.clone() } else { self.words_of(&m.head.name) }
    }

    /// Whether modes can be played with the rules of this match.
    pub(crate) fn has_modes(&self, s: &Setup) -> bool {
        !s.campaign && (s.scripted() || self.world.host() && !self.world.modes.is_empty())
    }

    /// The line of the rules that opens the page: what takes part.
    pub(crate) fn modes_line(&self, s: &Setup) -> String {
        let all: Vec<String> = s.scripts().map(|m| if s.map_script() == Some(m) { self.t("mode-of-map") } else { self.name_of_mode(m) }).collect();
        if all.is_empty() { self.t("modes-none") } else { all.join(", ") }
    }

    fn mode_items(&self, s: &Setup) -> Items {
        self.kept("mode-list", &self.at.modes, || {
            let mut out = Vec::new();
            if let Some(m) = s.map_script() {
                out.push(Item { sign: Some(Sign::Check), note: self.name_of_mode(m).into(), ..Item::new(self.id(OF_MAP), &self.t("mode-of-map")) });
            }
            let there = |m: &&Mode| !self.world.host() || !self.world.modes.iter().any(|f| f.id == m.id);
            for m in s.modes.iter().filter(there) {
                out.push(Item { sign: Some(Sign::Check), note: m.head.author.as_str().into(), ..Item::new(self.id(&format!("mode:{}", m.id)), &self.name_of_mode(m)) });
            }
            for f in self.world.modes.iter().filter(|_| self.world.host()) {
                let taken = s.modes.iter().any(|m| m.id == f.id);
                let (name, note, sign) = match &f.mode {
                    Ok(m) => (self.name_of_mode(m), m.head.author.clone(), taken.then_some(Sign::Check)),
                    Err(_) => (f.id.clone(), self.t("mode-broken"), Some(Sign::Cross)),
                };
                out.push(Item { sign, note: note.into(), ..Item::new(self.id(&format!("mode:{}", f.id)), &name) });
            }
            out
        })
    }

    fn mode_row<'a>(&'a self, s: &'a Setup, name: &str) -> Option<Row<'a>> {
        if name == OF_MAP {
            return s.map_script().map(Row::Map);
        }
        let id = name.strip_prefix("mode:")?;
        let taken = s.modes.iter().find(|m| m.id == id).map(Row::Taken);
        taken.or_else(|| self.world.modes.iter().find(|f| f.id == id).map(Row::There))
    }

    fn mode_story(&self, s: &Setup, row: &Row) -> Body {
        let m = match row {
            Row::Map(m) | Row::Taken(m) => *m,
            Row::There(Found { mode: Ok(m), .. }) => m,
            Row::There(f) => {
                let why = f.mode.as_ref().err().map_or("", String::as_str);
                let text = format!("{}\n\n{}", plain(&self.t("mode-broken-text")), plain(&mistakes::said(why, self.world.language.tag())));
                return Body::Story { title: f.id.as_str().into(), text: text.into(), pic: None };
            }
        };
        let h = &m.head;
        let mut text = vec![plain(&self.words_of(&h.about))];
        if matches!(row, Row::Map(_)) {
            text.push(plain(&self.t("mode-of-map-help")));
        }
        if !h.seat.is_empty() {
            text.push(plain(&self.tw("mode-seat", &[("name", &self.words_of(&h.seat_name))])));
        }
        if !h.areas.is_empty() {
            text.push(plain(&self.tw("mode-areas", &[("names", &h.areas.join(", "))])));
        }
        let missing: Vec<String> = s.games().into_iter().filter(|g| !m.plays(*g)).map(|g| self.t(&format!("game-{}", tag(g)))).collect();
        if !missing.is_empty() {
            text.push(format!("*{}*", plain(&self.tw("mode-not-for", &[("games", &missing.join(", "))]))));
        }
        let fixed: Vec<String> = h.options.iter().filter_map(|(key, v)| self.fixed_line(key, *v)).map(|l| format!("• {}", plain(&l))).collect();
        if !fixed.is_empty() {
            text.push(format!("*{}*\n{}", plain(&self.t("mode-fixes")), fixed.join("\n")));
        }
        if !h.author.is_empty() {
            text.push(plain(&self.tw("by", &[("name", &h.author)])));
        }
        text.retain(|t| !t.is_empty());
        let title = if matches!(row, Row::Map(_)) && h.name.is_empty() { self.t("mode-of-map") } else { self.name_of_mode(m) };
        Body::Story { title: title.into(), text: text.join("\n\n").into(), pic: None }
    }

    fn fixed_line(&self, key: &str, value: i32) -> Option<String> {
        let o = self.world.options.iter().find(|o| o.key == key)?;
        Some(format!("{}: {}", self.option_name(o), self.value_name(o, value)))
    }

    /// Whose script does not let people change an option of the match.
    pub(crate) fn fixed_by(&self, s: &Setup, key: &str) -> Option<String> {
        let m = s.scripts().find(|m| m.head.options.iter().any(|o| o.0 == key))?;
        let name = if s.map_script() == Some(m) { self.t("mode-of-map") } else { self.name_of_mode(m) };
        Some(self.tw("mode-fixed", &[("name", &name)]))
    }

    fn mode_settings(&self, m: &Mode) -> Vec<Entry> {
        let host = self.world.host();
        let one = |c: &Choice| {
            let name = if c.text.is_empty() { c.key.clone() } else { self.words_of(&c.text) };
            let about = self.words_of(&c.about);
            let help = if host { about } else { format!("{about} {}", self.t("host-decides")) };
            let value = m.value(&c.key).unwrap_or_default();
            let control = match &value {
                Setting::Switch(on) => Value::Switch(*on),
                Setting::Number(n) if c.to.saturating_sub(c.from) <= SLIDER => {
                    Value::Slider { v: *n as f32, from: c.from as f32, to: c.to as f32, step: 1.0, unit: " ".into() }
                }
                Setting::Number(n) => {
                    let ends = [c.from, c.to].map(|n| if matches!(n, i64::MIN | i64::MAX) { String::new() } else { n.to_string() });
                    let hint = if ends.iter().all(String::is_empty) { String::new() } else { ends.join(" – ") };
                    Value::Text { text: n.to_string().into(), hint: hint.trim().into(), most: 20 }
                }
                Setting::Text(t) if c.choices.is_empty() => Value::Text { text: t.as_str().into(), hint: "".into(), most: MOST_TYPED },
                Setting::Text(t) => Value::Choice {
                    names: c.choices.iter().map(|w| self.words_of(&w.1).into()).collect(),
                    at: c.choices.iter().position(|w| w.0 == *t).unwrap_or(0),
                },
            };
            Entry { off: !host, changed: value != c.usual, ..Entry::new(self.id(&format!("set:{}", c.key)), &name, help.trim(), control) }
        };
        m.head.settings.iter().map(one).collect()
    }

    pub(crate) fn modes(&self) -> Page {
        let mut p = Page::new("modes", "modes", &self.t("modes"));
        let Some(s) = self.world.setup.as_ref().filter(|s| self.has_modes(s)) else {
            return p.with("story", self.empty("modes-none", "modes-none-text"));
        };
        let (l, items, host) = (&self.at.modes, self.mode_items(s), self.world.host());
        let seen = self.seen_row(&items, l).and_then(|n| self.mode_row(s, &n));
        p = match &seen {
            Some(row) => p.with("list", Body::Items(items.clone())).with("story", self.mode_story(s, row)),
            None => p.with("story", self.empty("modes-none", "modes-none-text")),
        };
        let chosen = self.chosen_row(&items, l).and_then(|n| self.mode_row(s, &n));
        // (as long as somebody only looks, the settings are those of what is chosen)
        if let Some(Row::Map(m) | Row::Taken(m)) = &chosen {
            let rules = self.mode_settings(m);
            if !rules.is_empty() {
                p = p.with("rules", Body::Options(rules.into()));
            }
        }
        let mut act = Vec::new();
        match &chosen {
            Some(Row::Taken(m)) if host => act.push(Item { note: self.name_of_mode(m).into(), ..self.main("remove", "mode-remove", Some(Sign::Cross)) }),
            Some(Row::There(Found { mode: Ok(m), .. })) if host => {
                let locked = s.games().into_iter().any(|g| !m.plays(g));
                act.push(Item { note: self.name_of_mode(m).into(), locked, ..self.main("take", "mode-take", Some(Sign::Plus)) });
            }
            _ => {}
        }
        act.push(if act.is_empty() { self.main("done", "starts-done", Some(Sign::Check)) } else { self.small("done", "starts-done", Some(Sign::Check)) });
        p = p.with("act", Body::Items(Items::new("mode-act", act)));
        if host && self.world.can.folders && self.world.modes_folder.is_some() {
            p = p.with("more", self.small_items("mode-more", vec![self.small("folder", "modes-folder", None)]));
        }
        p.with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    pub(crate) fn on_modes(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let Some(s) = self.world.setup.clone() else { return };
        let items = self.mode_items(&s);
        let row = name.starts_with("mode:");
        match (&e.what, name) {
            (What::Press, "done") => return self.back(ui),
            (What::Press, "folder") => {
                if let Some(f) = self.world.modes_folder.clone() {
                    // (what is asked for is a file, and its folder is shown)
                    self.out(Out::ShowFolder(f.join("mode.lua")));
                }
                return;
            }
            // (pressing what is chosen takes it, or not any more)
            (What::Press, _) if row && !self.choose_row("modes", &items, name) => return,
            _ => {}
        }
        if !self.world.host() {
            return;
        }
        let Some(chosen) = self.chosen_row(&items, &self.at.modes) else { return };
        let id = chosen.strip_prefix("mode:").unwrap_or_default().to_owned();
        if let Some(key) = name.strip_prefix("set:") {
            let of_map = &*chosen == OF_MAP;
            let mode = if of_map { s.map_script() } else { s.modes.iter().find(|m| m.id == id) };
            let Some(c) = mode.and_then(|m| m.head.settings.iter().find(|c| c.key == key)) else { return };
            let value = match &e.what {
                What::Switch(on) => Setting::Switch(*on),
                What::Slide(v) => Setting::Number(v.round() as i64),
                What::Choose(n) => match c.choices.get(*n) {
                    Some(w) => Setting::Text(w.0.clone()),
                    None => return,
                },
                // (as long as it is no number that is allowed, it stays as it was)
                What::Text(t) if matches!(c.usual, Setting::Number(_)) => match t.trim().parse() {
                    Ok(n) if (c.from..=c.to).contains(&n) => Setting::Number(n),
                    _ => return,
                },
                What::Text(t) if c.choices.is_empty() => Setting::Text(t.chars().take(MOST_TYPED).collect()),
                _ => return,
            };
            return self.change(|s| _ = s.choose((!of_map).then_some(id.as_str()), key, value));
        }
        match (self.mode_row(&s, &chosen), name) {
            (Some(Row::Taken(_)), _) if row || name == "remove" => {
                self.change(|s| s.remove_mode(&id));
                self.options_again();
            }
            (Some(Row::There(Found { mode: Ok(m), .. })), _) if row || name == "take" => {
                let m = m.clone();
                let mut done = true;
                self.change(|s| done = s.add_mode(m));
                if !done {
                    ui.notify(&self.t("mode-too-many"), 4.0);
                }
            }
            _ => {}
        }
        self.lists.borrow_mut().remove("mode-list");
    }

    /// What a mode had fixed is as the preset says again.
    fn options_again(&mut self) {
        let Some(p) = self.rules_preset() else { return };
        let game = self.game_of_match();
        let values: Vec<(String, i32)> = self.world.options.iter().filter(|o| o.lobby && o.presets.is_some()).map(|o| (o.key.clone(), self.usual_rule(p, o, game))).collect();
        self.change(|s| {
            let mut all = s.options.clone();
            for (key, v) in &mut all {
                if let Some(o) = values.iter().find(|o| o.0 == *key) {
                    *v = o.1;
                }
            }
            s.set_options(all);
        });
    }
}
