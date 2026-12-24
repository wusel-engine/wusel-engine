// SPDX-License-Identifier: GPL-3.0-or-later

//! Presets: a set of options and numbers with a name, to keep and to share as
//! a text.

use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
    words::plain,
    world::*,
};
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;
use wusel_input::action::Action;
use wusel_stats::Changes;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

/// More than anybody will ever change.
const MOST_NUMBERS: usize = 50_000;

/// Names of what the shared text is based on.
const BASES: [&str; 3] = ["vanilla", "vanilla-plus", "recommended"];

/// The first few of many.
fn few(names: &[String]) -> String {
    let more = names.len().saturating_sub(8);
    let mut all = names.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
    if more > 0 {
        all.push_str(&format!(" … (+{more})"));
    }
    all
}

/// What a preset shared as text says, by name.
pub(crate) fn to_json(p: &Preset, options: &[Opt]) -> Json {
    // unknown things first: what this version knows is stronger
    let mut all = p.unknown.clone();
    let mut values = match all.remove("values") {
        Some(Json::Object(v)) => v,
        _ => Map::new(),
    };
    for o in options.iter().filter(|o| o.presets.is_some()) {
        let v = p.value(o);
        // the usual values too: they may be others in a later version
        let v = match &o.kind {
            OptKind::Switch => json!(v != 0),
            OptKind::Choice(c) => json!(c.get(v.max(0) as usize).map_or("", |c| c.id.as_str())),
            OptKind::Amount { .. } => json!(v),
        };
        values.insert(o.key.clone(), v);
    }
    all.insert("name".into(), json!(p.name));
    all.insert("base".into(), json!(BASES[p.base.min(2)]));
    all.insert("values".into(), Json::Object(values));
    all.insert("numbers".into(), json!(p.numbers));
    Json::Object(all)
}

/// What came out of a text, and what could not be taken as it was.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Read {
    pub preset: Preset,
    pub unknown: Vec<String>,
    pub limited: Vec<String>,
}

pub(crate) fn from_json(data: Json, options: &[Opt], numbers: &[Numbers]) -> Option<Read> {
    let Json::Object(mut all) = data else { return None };
    let mut out = Read::default();
    let name: String = all.remove("name")?.as_str()?.chars().filter(|c| !c.is_control()).take(60).collect();
    out.preset.name = name.trim().into();
    let base = all.remove("base");
    out.preset.base = base.and_then(|b| BASES.iter().position(|x| Some(*x) == b.as_str())).unwrap_or(2);
    let values = match all.remove("values") {
        Some(Json::Object(v)) => v,
        _ => Map::new(),
    };
    let mut strange = Map::new();
    for (key, v) in values {
        let Some(o) = options.iter().find(|o| o.key == key && o.presets.is_some()) else {
            out.unknown.push(key.clone());
            strange.insert(key, v);
            continue;
        };
        let read = match (&o.kind, &v) {
            (OptKind::Switch, Json::Bool(on)) => Some(*on as i32),
            (OptKind::Choice(all), Json::String(id)) => all.iter().position(|c| c.id == *id).map(|n| n as i32),
            (OptKind::Amount { .. }, Json::Number(n)) => n.as_i64().map(|n| n.clamp(i32::MIN.into(), i32::MAX.into()) as i32),
            _ => None,
        };
        let taken = read.map(|v| o.kind.limit(v));
        if taken.is_none() || taken != read {
            out.limited.push(key.clone());
        }
        if let Some(v) = taken {
            out.preset.values.insert(key, v);
        }
    }
    if !strange.is_empty() {
        all.insert("values".into(), Json::Object(strange));
    }
    if let Some(n) = all.remove("numbers") {
        let read: BTreeMap<String, Changes> = serde_json::from_value(n).ok()?;
        if read.values().map(|c| c.0.len()).sum::<usize>() > MOST_NUMBERS {
            return None;
        }
        for (game, changes) in &read {
            // of a game that is not here nothing can be said
            let Some(known) = numbers.iter().find(|n| n.tag == *game) else { continue };
            let report = changes.report(&known.stats);
            out.unknown.extend(report.unknown);
            out.limited.extend(report.limited.into_iter().map(|l| l.0));
        }
        out.preset.numbers = read.into_iter().filter(|(_, c)| !c.is_empty()).collect();
    }
    out.preset.unknown = all;
    Some(out)
}

impl Menu {
    // ---- changing them ----

    pub(crate) fn use_preset(&mut self, n: usize) {
        if self.world.preset_fixed.is_some() || n >= self.world.presets.len() {
            return;
        }
        self.world.preset = n;
        self.out(Out::UsePreset(self.world.presets[n].id.clone()));
        self.set_rules();
    }

    /// A name nobody has yet.
    fn free_name(&self, name: &str) -> String {
        let taken = |x: &str| self.world.presets.iter().any(|p| self.preset_name(p) == x);
        let name = if name.trim().is_empty() { self.t("preset-unnamed") } else { name.trim().to_string() };
        if !taken(&name) {
            return name;
        }
        (2..).map(|n| format!("{name} {n}")).find(|x| !taken(x)).unwrap_or(name)
    }

    fn free_id(&mut self) -> String {
        loop {
            let id = format!("own-{:08x}", self.chance() as u32);
            if !self.world.presets.iter().any(|p| p.id == id) {
                return id;
            }
        }
    }

    /// Its number.
    pub(crate) fn copy_preset(&mut self, n: usize, name: &str) -> usize {
        let old = self.world.presets[n].clone();
        // all values: a copy stays as it is when the built-in one changes
        let values = self.world.options.iter().filter(|o| o.presets.is_some()).map(|o| (o.key.clone(), old.value(o))).collect();
        let p = Preset { id: self.free_id(), name: self.free_name(name), built_in: false, values, ..old };
        self.world.presets.push(p);
        self.world.presets.len() - 1
    }

    fn preset_at(&self, id: &str) -> Option<usize> {
        self.world.presets.iter().position(|p| p.id == id)
    }

    pub(crate) fn rename_preset(&mut self, id: &str, name: String) {
        let Some(n) = self.preset_at(id).filter(|n| !self.world.presets[*n].built_in) else { return };
        if self.world.presets[n].name != name {
            self.world.presets[n].name = self.free_name(&name);
            self.save_preset(n);
        }
    }

    pub(crate) fn delete_preset(&mut self, id: &str) {
        let Some(n) = self.preset_at(id).filter(|n| !self.world.presets[*n].built_in) else { return };
        let base = self.world.presets.remove(n).base;
        self.out(Out::DeletePreset(id.into()));
        if self.world.preset == n {
            // what it was made from
            let name = BASES[base.min(2)];
            self.use_preset(self.preset_at(name).unwrap_or(0));
        } else if self.world.preset > n {
            self.world.preset -= 1;
        }
    }

    pub(crate) fn take_preset(&mut self, ui: &mut Ui, mut p: Preset) {
        (p.id, p.name, p.built_in) = (self.free_id(), self.free_name(&p.name), false);
        let row = format!("preset:{}", p.id);
        self.world.presets.push(p);
        let n = self.world.presets.len() - 1;
        self.save_preset(n);
        self.at.presets.chosen = row;
        if self.page() != "presets" {
            self.open(ui, "presets");
        }
    }

    /// The text of the clipboard, or of whatever somebody opened.
    pub fn pasted(&mut self, ui: &mut Ui, text: &str) {
        use wusel_share::{Error, Kind};
        let s = match wusel_share::find(text) {
            Ok(s) => s,
            Err(Error::None) if self.pasted_key(ui, text) => return,
            Err(e) => {
                let key = match e {
                    Error::None => "paste-none",
                    Error::Cut => "paste-cut",
                    Error::Damaged => "paste-damaged",
                    Error::Newer => "paste-newer",
                };
                let text = self.t(key);
                return self.error(ui, &text);
            }
        };
        match s.kind {
            Kind::Preset => self.pasted_preset(ui, s),
            Kind::Map => self.out(Out::ReadRecipe(s.data)),
            Kind::Ai => self.out(Out::ReadMind(s.data)),
        }
    }

    fn pasted_preset(&mut self, ui: &mut Ui, s: wusel_share::Shared) {
        let Some(r) = from_json(s.data, &self.world.options, &self.world.numbers) else {
            let text = self.t("paste-damaged");
            return self.error(ui, &text);
        };
        let mut lines = vec![self.tw("paste-from", &[("version", &s.engine)])];
        lines.push(self.preset_changes(&r.preset));
        if !r.unknown.is_empty() {
            lines.push(self.tw("paste-unknown", &[("names", &few(&r.unknown))]));
        }
        if !r.limited.is_empty() {
            lines.push(self.tw("paste-limited", &[("names", &few(&r.limited))]));
        }
        let title = if r.preset.name.is_empty() { self.t("preset-unnamed") } else { r.preset.name.clone() };
        let q = Question { title, text: lines.join("\n"), ..self.question("", "", &["cancel", "paste-take"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::TakePreset(Box::new(r.preset))));
    }

    // ---- the page ----

    fn changed_options<'a>(&'a self, p: &'a Preset) -> impl Iterator<Item = (&'a Opt, i32)> {
        self.world.options.iter().filter_map(move |o| {
            let (usual, v) = (o.presets?[p.base.min(2)], p.value(o));
            (usual != v).then_some((o, v))
        })
    }

    fn preset_changes(&self, p: &Preset) -> String {
        let base = self.t(&format!("preset-{}", BASES[p.base.min(2)]));
        let options = self.changed_options(p).count().to_string();
        let numbers: usize = p.numbers.values().map(|c| c.0.len()).sum();
        self.tw("preset-changes", &[("base", &base), ("options", &options), ("numbers", &numbers.to_string())])
    }

    /// One line about it.
    pub(crate) fn preset_text(&self, p: &Preset) -> String {
        if p.built_in { self.t(&format!("preset-{}-desc", p.id)) } else { self.preset_changes(p) }
    }

    fn preset_items(&self) -> Items {
        self.kept("preset-list", &self.at.presets, || {
            let make = |(n, p): (usize, &Preset)| Item {
                sign: (n == self.world.preset).then_some(Sign::Check),
                note: if n == self.world.preset { self.t("preset-in-use").into() } else { "".into() },
                ..Item::new(self.id(&format!("preset:{}", p.id)), &self.preset_name(p))
            };
            self.world.presets.iter().enumerate().map(make).collect()
        })
    }

    fn preset_named(&self, name: &str) -> Option<usize> {
        self.preset_at(name.strip_prefix("preset:")?)
    }

    pub(crate) fn presets(&self) -> Page {
        let l = &self.at.presets;
        let items = self.preset_items();
        let mut page = Page::new("presets", "presets", &self.t("presets"));
        if let Some(why) = &self.world.preset_fixed {
            page = page.note(why);
        }
        let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
        page = page.with("list", Body::Items(items.clone())).first(first);
        if let Some(p) = self.seen_row(&items, l).and_then(|n| self.preset_named(&n)).map(|n| &self.world.presets[n]) {
            let mut text = plain(&self.preset_text(p));
            let changed: Vec<String> =
                self.changed_options(p).map(|(o, v)| format!("{}: *{}*", plain(&self.option_name(o)), plain(&self.value_name(o, v)))).collect();
            if !changed.is_empty() {
                text = format!("{text}\n\n{}", changed.join("\n"));
            }
            for (game, c) in &p.numbers {
                let n = c.0.len().to_string();
                text = format!("{text}\n{}", plain(&self.tw("preset-numbers", &[("game", &self.t(&format!("game-{game}"))), ("n", &n)])));
            }
            page = page.with("story", Body::Story { title: self.preset_name(p).into(), text: text.into(), pic: None });
        }
        if let Some(n) = self.chosen_row(&items, l).and_then(|n| self.preset_named(&n)) {
            let p = &self.world.presets[n];
            let mut go = Item { note: self.preset_name(p).into(), ..self.main("use", "preset-use", Some(Sign::Check)) };
            if let Some(why) = &self.world.preset_fixed {
                (go.locked, go.help) = (true, why.as_str().into());
            } else if n == self.world.preset {
                (go.locked, go.help) = (true, self.t("preset-in-use").into());
            }
            let mut act = vec![go, self.small("copy", "preset-copy", Some(Sign::Plus))];
            if !p.built_in {
                act.push(self.small("rename", "rename", None));
            }
            act.push(self.small("share", "preset-share", None));
            if !p.built_in {
                act.push(self.small("delete", "delete", Some(Sign::Cross)));
            }
            page = page.with("act", Body::Items(Items::new("preset-act", act)));
        }
        page.with("more", self.small_items("preset-more", vec![self.small("paste", "preset-paste", None)]))
            .with("help", Body::Explain(2))
            .hint(Action::Confirm, &self.t("hint-choose"))
    }

    pub(crate) fn on_presets(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if e.what != What::Press {
            return;
        }
        if name == "paste" {
            return self.out(Out::Paste);
        }
        let items = self.preset_items();
        let mut what = name;
        if name.starts_with("preset:") {
            if !self.choose_row("presets", &items, name) {
                return;
            }
            what = "use";
        }
        let Some(n) = self.chosen_row(&items, &self.at.presets).and_then(|n| self.preset_named(&n)) else { return };
        let p = self.world.presets[n].clone();
        match what {
            "use" => self.use_preset(n),
            "copy" => {
                let name = self.preset_name(&p);
                let new = self.copy_preset(n, &name);
                self.at.presets.chosen = format!("preset:{}", self.world.presets[new].id);
                self.save_preset(new);
                let (id, name) = (self.world.presets[new].id.clone(), self.world.presets[new].name.clone());
                self.rename(ui, "preset", &id, &name);
            }
            "rename" => self.rename(ui, "preset", &p.id, &p.name),
            "share" => {
                let named = Preset { name: self.preset_name(&p), ..p };
                let text = wusel_share::encode(wusel_share::Kind::Preset, &self.world.version, &to_json(&named, &self.world.options));
                self.copy(ui, text);
            }
            "delete" => self.ask_delete(ui, &p.name, Then::DeletePreset(p.id)),
            _ => {}
        }
    }
}
