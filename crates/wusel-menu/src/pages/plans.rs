// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole matches to arrange again: as last time, and those that somebody has given a name. The page
//! of random maps has the same list, with the settings of random maps.

use super::{
    List,
    free::Where,
    presets::few,
    shelf::now,
};
use crate::{
    memory::Plan,
    menu::{Menu, Over, Question, Then},
    out::Out,
    words::plain,
    world::*,
};
use std::collections::HashSet;
use wusel_input::action::Action;
use wusel_match::setup::Setup;
use wusel_options::clean_name;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

/// Players that a story names: nobody reads a hundred.
const PLAYERS: usize = 16;
/// Settings of a random map that it names.
const SETTINGS: usize = 12;
/// Letters of a name.
const NAME: usize = 32;

#[derive(Default)]
pub struct Plans {
    pub list: List,
    /// Opened from the page of random maps: only what is one, and only that part of it.
    pub for_generator: bool,
}

/// What a row stands for.
enum Row {
    Last(Box<Plan>),
    Clean,
    Own(Box<Plan>),
}

impl Menu {
    /// The match that was begun last, or the random map somebody took last.
    fn last_plan(&self) -> Option<Plan> {
        let m = &self.world.memory;
        if self.at.plans.for_generator {
            return m.random.last.clone().filter(|r| self.shows(r.game)).map(|r| Plan { recipe: Some(r), ..Plan::default() });
        }
        m.last.clone().filter(|p| self.shows(p.game()))
    }

    fn plan_at(&self, name: &str) -> Option<Row> {
        Some(match name.strip_prefix("plan:")? {
            "last" => Row::Last(Box::new(self.last_plan()?)),
            "clean" => Row::Clean,
            id => Row::Own(Box::new(self.world.plans.iter().find(|p| p.id == id)?.clone())),
        })
    }

    /// What it is on.
    fn plan_map(&self, p: &Plan) -> String {
        match (&p.recipe, &p.setup) {
            (Some(r), _) => self.tw("map-generated", &[("seed", &r.seed)]),
            (None, Some(s)) => s.map.name.clone(),
            _ => String::new(),
        }
    }

    fn plan_items(&self) -> Items {
        let l = &self.at.plans;
        self.kept("plan-list", &l.list, || {
            let fits = |texts: &[&str]| Menu::fits(&l.list.text, texts);
            let row = |id: &str, name: &str, sign: Option<Sign>, p: Option<&Plan>| {
                let map = p.map_or(String::new(), |p| self.plan_map(p));
                let players = p.and_then(|p| p.setup.as_ref()).map_or(String::new(), |s| self.room_line(s));
                let item = Item {
                    sign,
                    badge: p.map_or("", |p| badge(tag(p.game()))).into(),
                    note: Menu::line(&[&map, &players]).into(),
                    ..Item::new(self.id(&format!("plan:{id}")), name)
                };
                if p.is_some_and(|p| !self.world.installed(tag(p.game()))) { Menu::lock(item) } else { item }
            };
            let mut all = Vec::new();
            let last = self.t("plan-last");
            if let Some(p) = self.last_plan().filter(|p| fits(&[&last, &self.plan_map(p)])) {
                all.push(row("last", &last, Some(Sign::Right), Some(&p)));
            }
            let clean = self.t("plan-clean");
            if !l.for_generator && fits(&[&clean]) {
                all.push(row("clean", &clean, Some(Sign::Plus), None));
            }
            let mut own: Vec<&Plan> = self.world.plans.iter().filter(|p| self.shows(p.game()) && (!l.for_generator || p.recipe.is_some())).collect();
            own.retain(|p| fits(&[&p.name, &self.plan_map(p)]));
            // those with a star first, and then what somebody needed last
            own.sort_by_key(|p| (!p.star, std::cmp::Reverse(p.used.max(p.added)), p.name.clone()));
            all.extend(own.into_iter().map(|p| row(&p.id, &p.name, p.star.then_some(Sign::Star), Some(p))));
            all
        })
    }

    /// Everything about it, a line for each thing.
    fn plan_lines(&self, p: &Plan) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(s) = p.setup.as_ref().filter(|_| !self.at.plans.for_generator) {
            let times = if s.repeat.is_once() { String::new() } else { format!("{} × {}", s.repeat.across, s.repeat.down) };
            out.push(Menu::line(&[&self.t(&format!("game-{}", tag(s.map.game))), &self.plan_map(p), &times, &self.room_line(s)]));
            out.extend(self.other_goal(s));
            if let Some(name) = self.rules_name(&s.called) {
                out.push(format!("{}: {name}", self.t("rules-word")));
            }
            if let Some(d) = self.door_names().into_iter().find(|d| d.0 == p.door && d.0 != Door::Here) {
                out.push(format!("{}: {}", self.t("door"), d.1));
            }
            out.push(String::new());
            out.extend(self.plan_players(s));
            return out;
        }
        let Some(r) = &p.recipe else { return out };
        out.push(self.t(&format!("game-{}", tag(r.game))));
        out.push(self.tw("paste-seed", &[("seed", &r.seed)]));
        // (the settings are described for one game at a time)
        if r.game == self.at.generator.recipe.game {
            let other = self.world.generator.dials.iter().filter_map(|d| {
                let v = r.values.get(&d.id).filter(|v| **v != d.usual)?;
                Some(format!("{}: {}", self.text(&d.name), self.setting_name(d, v)?))
            });
            out.extend(other.take(SETTINGS));
        }
        if r.sketch.is_some() {
            out.push(self.t("has-sketch"));
        }
        out
    }

    fn setting_name(&self, d: &Dial, v: &Setting) -> Option<String> {
        Some(match (&d.kind, v) {
            (DialKind::Switch, Setting::On(on)) => self.t(if *on { "on" } else { "off" }),
            (DialKind::Choice(all), Setting::Name(n)) => self.text(&all.iter().find(|c| c.id == *n)?.text),
            (DialKind::Amount { unit, .. }, Setting::Number(n)) => format!("{n} {unit}").trim_end().into(),
            _ => return None,
        })
    }

    /// `1. Anna · Romans · Team 1`
    fn plan_players(&self, s: &Setup) -> Vec<String> {
        let there = s.players();
        let one = |n: &u8| {
            let p = s.place(*n)?;
            let names: Vec<&str> = s.at(*n).map(|p| p.name.as_str()).filter(|n| !n.is_empty()).collect();
            let who = match &p.computer {
                Some(c) => self.computer_name(c),
                // (whoever shares a match does not say who is here)
                None if names.is_empty() => self.tw("player-number", &[("n", &n.to_string())]),
                None => names.join(" + "),
            };
            let team = if p.team == 0 { String::new() } else { self.team_name(p.team) };
            let under = self.tribe_under(s, *n).map_or_else(String::new, |u| u.text.to_string());
            Some(format!("{n}. {}", Menu::line(&[&who, &self.tribe_at(s, *n), &under, &team])))
        };
        let mut out: Vec<String> = there.iter().take(PLAYERS).filter_map(one).collect();
        if there.len() > PLAYERS {
            out.push(format!("… (+{})", there.len() - PLAYERS));
        }
        out
    }

    fn plan_story(&self, name: &str, p: &Plan) -> Body {
        let at = self.map_of(p);
        let pic = if let Where::At(path) = &at { self.pic(Picture::Map(path.clone())) } else { None };
        let mut text = plain(&self.plan_lines(p).join("\n"));
        if p.setup.is_some() && at == Where::Nowhere && self.world.maps_done && self.world.installed(tag(p.game())) {
            text = format!("*{}*\n\n{text}", plain(&self.t("plan-no-map")));
        }
        Body::Story { title: name.into(), text: text.into(), pic }
    }

    pub(crate) fn plans(&self) -> Page {
        let (l, items) = (&self.at.plans, self.plan_items());
        let mut p = Page::new("plans", "plans", &self.t("plans"));
        let nothing = items.items.is_empty() && l.list.text.is_empty();
        if nothing {
            p = p.with("story", self.empty("plans-none", "plans-none-text"));
        } else {
            p = p.with("search", self.search("search", &l.list.text, "search"));
            p = match self.seen_row(&items, &l.list).and_then(|n| self.plan_at(&n)) {
                Some(row) => {
                    let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
                    let story = match &row {
                        Row::Last(p) => self.plan_story(&self.t("plan-last"), p),
                        Row::Clean => Body::Story { title: self.t("plan-clean").into(), text: plain(&self.t("plan-clean-text")).into(), pic: None },
                        Row::Own(p) => self.plan_story(&p.name, p),
                    };
                    p.with("list", Body::Items(items.clone())).with("story", story).first(first)
                }
                None => p.with("story", self.empty("no-hits", "no-hits-text")).first("search"),
            };
            let chosen = self.chosen_row(&items, &l.list).and_then(|n| self.plan_at(&n));
            let titled = |name: String| self.main_for("take", "plan-take", Some(Sign::Check), &name);
            let mut act: Vec<Item> = Vec::new();
            act.extend(chosen.as_ref().map(|c| match c {
                Row::Last(_) => titled(self.t("plan-last")),
                Row::Clean => titled(self.t("plan-clean")),
                Row::Own(p) => titled(p.name.clone()),
            }));
            // (what can be done with one's own stays in its place beside the others)
            if !act.is_empty() && !self.world.plans.is_empty() {
                let (own, star) = if let Some(Row::Own(p)) = &chosen { (true, p.star) } else { (false, false) };
                act.extend([
                    self.small_if(own, "star", if star { "preset-unstar" } else { "plan-star" }, Some(Sign::Star)),
                    self.small_if(own, "share", "preset-share", None),
                    self.small_if(own, "rename", "rename", None),
                    self.small_if(own, "delete", "delete", Some(Sign::Cross)),
                ]);
            }
            if !act.is_empty() {
                p = p.with("act", Body::Items(Items::new("plan-act", act)));
            }
        }
        let mut more = Vec::new();
        if self.plan_to_save().is_some() {
            more.push(self.small("save", "plan-save", Some(Sign::Plus)));
        }
        more.push(self.small("paste", "paste-text", None));
        p.with("more", self.small_items("plan-more", more))
            .with("help", Body::Explain(2))
            .hint(Action::Confirm, &self.t("hint-choose"))
            .hint(Action::Search, &self.t("search"))
    }

    pub(crate) fn on_plans(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Text(t), "search") => return self.at.plans.list.text = t.clone(),
            (What::Press, "save") => return self.ask_plan_name(ui),
            (What::Press, "paste") => return self.out(Out::Paste),
            (What::Press, _) => {}
            _ => return,
        }
        let items = self.plan_items();
        let row = name.starts_with("plan:");
        if row && !self.choose_row("plans", &items, name) {
            return;
        }
        let Some(chosen) = self.chosen_row(&items, &self.at.plans.list).and_then(|n| self.plan_at(&n)) else { return };
        match (if row { "take" } else { name }, chosen) {
            ("take", Row::Clean) => {
                self.recall(None, true);
                self.open(ui, "free");
            }
            ("take", Row::Last(p) | Row::Own(p)) => self.take_plan(ui, *p),
            ("star", Row::Own(p)) => self.change_plan(&p.id, |p| p.star = !p.star),
            ("share", Row::Own(p)) => {
                let text = wusel_share::encode(wusel_share::Kind::Match, &self.world.version, &p.to_share(&self.world.options));
                self.copy(ui, text);
            }
            ("rename", Row::Own(p)) => self.rename(ui, "plan", &p.id, &p.name),
            ("delete", Row::Own(p)) => self.ask_delete(ui, &p.name, Then::DropPlan(p.id.clone())),
            _ => {}
        }
    }

    pub(crate) fn show_plans(&mut self, ui: &mut Ui, for_generator: bool) {
        let l = &mut self.at.plans;
        l.for_generator = for_generator;
        l.list.text.clear();
        l.list.seen.clear();
        self.open(ui, "plans");
    }

    // ---- to keep and to take ----

    /// What the page before this one shows.
    fn plan_to_save(&self) -> Option<Plan> {
        if self.at.plans.for_generator {
            let r = &self.at.generator.recipe;
            return (!r.seed.is_empty()).then(|| Plan { recipe: Some(r.clone()), ..Plan::default() });
        }
        self.plan_now()
    }

    fn ask_plan_name(&mut self, ui: &mut Ui) {
        let Some(p) = self.plan_to_save() else { return };
        let name = self.free_name_of(&self.plan_map(&p), &self.plan_names(""));
        let q = Question { input: Some((name, self.t("new-name"), NAME)), ..self.question("plan-save", "", &["cancel", "save"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::NamePlan));
    }

    /// All but that of this one.
    fn plan_names(&self, but: &str) -> HashSet<String> {
        self.world.plans.iter().filter(|p| p.id != but).map(|p| p.name.clone()).collect()
    }

    pub(crate) fn save_plan(&mut self, ui: &mut Ui, name: &str) {
        if let Some(p) = self.plan_to_save() {
            self.keep_plan(ui, Plan { name: name.into(), ..p });
        }
    }

    pub(crate) fn add_plan(&mut self, ui: &mut Ui, p: Plan) {
        self.at.plans.for_generator &= p.recipe.is_some() && self.page() == "plans";
        self.keep_plan(ui, p);
    }

    /// One more, and it is shown.
    fn keep_plan(&mut self, ui: &mut Ui, p: Plan) {
        let id = loop {
            let id = format!("match-{:08x}", self.chance() as u32);
            if !self.world.plans.iter().any(|p| p.id == id) {
                break id;
            }
        };
        let name = if clean_name(&p.name).is_empty() { self.plan_map(&p) } else { p.name.clone() };
        let name = self.free_name_of(&name, &self.plan_names(""));
        let p = Plan { name, added: now(), used: 0, star: false, id: id.clone(), ..p };
        self.world.plans.push(p.clone());
        self.out(Out::SavePlan(Box::new(p)));
        self.show_plans(ui, self.at.plans.for_generator);
        self.at.plans.list.chosen = format!("plan:{id}");
    }

    fn change_plan(&mut self, id: &str, f: impl FnOnce(&mut Plan)) {
        let Some(p) = self.world.plans.iter_mut().find(|p| p.id == id) else { return };
        f(p);
        let p = Box::new(p.clone());
        self.out(Out::SavePlan(p));
    }

    pub(crate) fn rename_plan(&mut self, id: &str, name: &str) {
        let name = clean_name(name);
        if !name.is_empty() {
            let name = self.free_name_of(&name, &self.plan_names(id));
            self.change_plan(id, |p| p.name = name);
        }
    }

    pub(crate) fn drop_plan(&mut self, id: &str) {
        self.world.plans.retain(|p| p.id != id);
        self.out(Out::DeletePlan(id.into()));
    }

    /// Arrange it again.
    fn take_plan(&mut self, ui: &mut Ui, p: Plan) {
        let game = tag(p.game());
        if !self.world.installed(game) {
            let name = self.t(&format!("game-{game}"));
            let text = format!("{}\n\n{}", self.tw("campaign-no-game", &[("game", &name)]), self.t("files-how"));
            return self.no_files(ui, &name, text, game);
        }
        if !p.id.is_empty() {
            self.change_plan(&p.id, |p| p.used = now());
        }
        if self.at.plans.for_generator || p.setup.is_none() {
            let Some(r) = p.recipe else { return };
            if self.at.plans.for_generator {
                self.open(ui, "generator");
                return self.recipe(r);
            }
            self.take_generated(r);
            return self.open(ui, "free");
        }
        if !self.world.host() {
            return ui.notify(&self.t("host-decides"), 4.0);
        }
        self.recall(Some(p), true);
        self.open(ui, "free");
    }

    /// A match somebody has shared: shown before it is taken.
    pub(crate) fn pasted_plan(&mut self, ui: &mut Ui, data: &serde_json::Value) {
        let Some((p, strange)) = Plan::of_shared(data, &self.world.options, &self.world.numbers) else {
            let text = self.t("paste-damaged");
            return self.error(ui, &text);
        };
        // (the menu of one original game has no place for a match of another)
        if !self.shows(p.game()) {
            let text = self.t("paste-none");
            return self.error(ui, &text);
        }
        let all = std::mem::take(&mut self.at.plans.for_generator);
        let mut lines = self.plan_lines(&p);
        self.at.plans.for_generator = all;
        if !strange.is_empty() {
            lines.extend([String::new(), self.tw("paste-unknown", &[("names", &few(&strange))])]);
        }
        let title = if p.name.is_empty() { self.plan_map(&p) } else { p.name.clone() };
        let q = Question { title, text: lines.join("\n"), ..self.question("", "", &["cancel", "paste-take"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::TakePlan(Box::new(p))));
    }
}
