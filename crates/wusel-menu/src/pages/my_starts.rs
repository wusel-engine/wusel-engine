// SPDX-License-Identifier: GPL-3.0-or-later

//! "My start": what somebody sets for the economy in every match of Settlers IV, kept under a name.
//! Each people can have one of them, and then it is set by itself when a match begins. The menu only
//! knows it in words ([`MyStart::told`]); the client makes it from a match and gives it to the next.

use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
    world::tribe_tag,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use std::collections::{BTreeSet, HashSet};
use wusel_input::action::Action;
use wusel_match::{GameId, setup::Tribe};
use wusel_options::clean_name;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

/// So many of them have room side by side, and nobody needs more.
pub const MOST: usize = 10;
/// Letters of a name.
pub(super) const NAME: usize = 24;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MyStart {
    /// Of its file.
    #[serde(skip)]
    pub id: String,
    pub name: String,
    pub added: u64,
    /// Whoever plays one of them begins like this (`s4-1`, [`tribe_tag`]). No people has two.
    pub peoples: BTreeSet<String>,
    /// The parts of it that somebody has left out.
    pub without: BTreeSet<String>,
    /// All of it, as the client understands it.
    pub habits: Json,
    /// Its parts that are not as usual (`transport`, `shares`, `weapons`, `trades`, `tools`), and what
    /// is set there, in words.
    #[serde(skip)]
    pub told: Vec<(String, String)>,
}

impl Menu {
    /// The line that opens the page: only where Settlers IV can be played.
    pub(crate) fn starts_entry(&self) -> Option<Entry> {
        let here = self.shows(GameId::S4) && self.world.installed("s4") && self.world.over.is_none_or(|g| g == GameId::S4);
        here.then(|| Entry::new(self.id("my-starts"), &self.t("my-starts"), &self.t("my-starts-help"), Value::Press(self.t("option-show").into())))
    }

    fn start_shown(&self) -> Option<&MyStart> {
        let all = &self.world.starts;
        all.iter().find(|s| s.id == self.at.my_start).or(all.first())
    }

    /// Those of the game, and whoever else has one.
    fn start_peoples(&self) -> Vec<Tribe> {
        let w = &self.world;
        let has = |t: &Tribe| w.starts.iter().chain(&w.start_now).any(|s| s.peoples.contains(&tribe_tag(*t)));
        let all = GameId::S4.all_tribes().map(|number| Tribe { game: GameId::S4, number });
        all.filter(|t| !t.is_adopted() || has(t)).collect()
    }

    pub(crate) fn my_starts(&self) -> Page {
        let (all, over) = (&self.world.starts, self.world.start_now.is_some());
        let mut p = Page::new("my-starts", "my-starts", &self.t("my-starts"));
        let room = over && all.len() < MOST;
        let Some(s) = self.start_shown() else {
            p = p.with("story", self.empty("my-starts-none", if over { "my-starts-none-now" } else { "my-starts-none-text" }));
            let keep = || Items::new("start-act", vec![self.main("keep", "my-start-keep", Some(Sign::Plus))]);
            return if room { p.with("act", Body::Items(keep())) } else { p };
        };
        // (lines and no buttons: with large letters those would leave no room for the list)
        let line = |name: &str, title: &str, help: &str, word: &str| Entry::new(self.id(name), title, help, Value::Press(self.t(word).into()));
        let mut entries = Vec::new();
        if room {
            entries.push(line("keep", &self.t("my-start-keep"), &self.t("my-start-keep-help"), "save"));
        }
        entries.push(Entry::new(self.id("head:start-for"), &self.t("my-start-for"), "", Value::Head));
        let of = |t: Tribe| {
            let tag = tribe_tag(t);
            let other = all.iter().find(|o| o.id != s.id && o.peoples.contains(&tag));
            let help = other.map_or_else(|| self.t("my-start-for-help"), |o| self.tw("my-start-for-other", &[("name", &o.name)]));
            Entry::new(self.id(&format!("start-for:{tag}")), &self.tribe_name(t), &help, Value::Switch(s.peoples.contains(&tag)))
        };
        entries.extend(self.start_peoples().into_iter().map(of));
        entries.push(Entry::new(self.id("head:start-sets"), &self.t("my-start-sets"), "", Value::Head));
        let parts = s.told.iter().map(|(part, words)| {
            Entry::new(self.id(&format!("start-part:{part}")), &self.t(&format!("my-start-{part}")), words, Value::Switch(!s.without.contains(part)))
        });
        entries.extend(parts);
        entries.push(Entry::new(self.id("head:start"), &s.name, "", Value::Head));
        if over {
            entries.push(line("again", &self.t("my-start-again"), &self.t("my-start-again-help"), "save"));
        }
        entries.push(line("rename", &self.t("new-name"), "", "rename"));
        entries.push(line("delete", &self.tw("ask-delete", &[("name", &s.name)]), "", "delete"));
        p.first = entries.iter().find(|e| !matches!(e.value, Value::Head)).map(|e| e.id).unwrap_or_default();
        p.told = Some(self.told("my-starts-help", entries.iter().map(|e| e.id).filter(|id| self.name_of(*id).starts_with("start-part:")).collect()));
        if over && all.len() >= MOST {
            p = p.note(&self.t("my-start-full"));
        }
        if all.len() > 1 {
            let at = all.iter().position(|o| o.id == s.id).unwrap_or(0);
            let names = all.iter().map(|s| s.name.clone()).collect();
            p = p.with("tabs", Body::Pick(Pick { tabs: true, ..self.pick("group", "", names, at) })).opening("group");
        } else {
            p = p.note(&s.name);
        }
        p.with("main", Body::Options(entries.into())).hint(Action::Confirm, &self.t("hint-choose"))
    }

    pub(crate) fn on_my_starts(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if (&e.what, name) == (&What::Press, "keep") {
            return self.ask_start_name(ui);
        }
        let Some(s) = self.start_shown() else { return };
        let (id, called) = (s.id.clone(), s.name.clone());
        match (&e.what, name) {
            (What::Choose(n), "group") => {
                if let Some(s) = self.world.starts.get(*n) {
                    self.at.my_start = s.id.clone();
                }
            }
            (What::Press, "group") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Switch(on), _) if name.starts_with("start-for:") => {
                let tag = name["start-for:".len()..].to_string();
                if *on {
                    self.give_start(&id, &tag);
                } else {
                    self.change_start(&id, |s| _ = s.peoples.remove(&tag));
                }
            }
            (What::Switch(on), _) if name.starts_with("start-part:") => {
                let part = name["start-part:".len()..].to_string();
                self.change_start(&id, |s| _ = if *on { s.without.remove(&part) } else { s.without.insert(part) });
            }
            (What::More, _) if name.starts_with("start-part:") => {
                let part = &name["start-part:".len()..];
                let Some(text) = s.told.iter().find(|t| t.0 == part).map(|t| t.1.clone()) else { return };
                let q = Question { title: self.t(&format!("my-start-{part}")), text, ..self.question("", "", &["close"]) };
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Nothing));
            }
            (What::Press, "again") => {
                let q = Question { text: self.tw("ask-start-again", &[("name", &called)]), ..self.question("my-start-again", "", &["cancel", "save"]) };
                self.over(ui, None, Place::Center, Over::Ask(q, Then::StartAgain(id)));
            }
            (What::Press, "rename") => self.rename(ui, "start", &id, &called),
            (What::Press, "delete") => self.ask_delete(ui, &called, Then::DropStart(id)),
            _ => {}
        }
    }

    fn ask_start_name(&mut self, ui: &mut Ui) {
        let Some(now) = self.world.start_now.as_ref().filter(|_| self.world.starts.len() < MOST) else { return };
        let of = self.start_peoples().into_iter().find(|t| now.peoples.contains(&tribe_tag(*t)));
        let name = self.free_name_of(&of.map_or(String::new(), |t| self.tribe_name(t)), &self.start_names(""));
        let q = Question { input: Some((name, self.t("new-name"), NAME)), ..self.question("my-start-keep", "my-start-keep-text", &["cancel", "save"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::NameStart));
    }

    /// All but that of this one.
    fn start_names(&self, but: &str) -> HashSet<String> {
        self.world.starts.iter().filter(|s| s.id != but).map(|s| s.name.clone()).collect()
    }

    /// What is set in the match below gets this name, and its people begin like this from now on.
    pub(crate) fn keep_start(&mut self, ui: &mut Ui, name: &str) {
        if self.world.starts.len() >= MOST {
            return;
        }
        let Some(now) = self.world.start_now.clone() else { return };
        let id = loop {
            let id = format!("start-{:08x}", self.chance() as u32);
            if !self.world.starts.iter().any(|s| s.id == id) {
                break id;
            }
        };
        let name = self.free_name_of(name, &self.start_names(""));
        let peoples = now.peoples.clone();
        self.world.starts.push(MyStart { id: id.clone(), name, added: super::shelf::now(), peoples: BTreeSet::new(), ..now });
        self.at.my_start = id.clone();
        if peoples.is_empty() {
            self.change_start(&id, |_| {});
        }
        peoples.iter().for_each(|tag| self.give_start(&id, tag));
        if self.page() != "my-starts" {
            self.open(ui, "my-starts");
        }
    }

    /// It is set to what counts in the match below, for the same peoples.
    pub(crate) fn start_again(&mut self, id: &str) {
        let Some(now) = self.world.start_now.clone() else { return };
        self.change_start(id, |s| (s.habits, s.told) = (now.habits, now.told));
    }

    /// This people begins with it, and with no other one.
    fn give_start(&mut self, id: &str, tag: &str) {
        let others: Vec<String> = self.world.starts.iter().filter(|s| s.id != id && s.peoples.contains(tag)).map(|s| s.id.clone()).collect();
        others.iter().for_each(|o| self.change_start(o, |s| _ = s.peoples.remove(tag)));
        self.change_start(id, |s| _ = s.peoples.insert(tag.into()));
    }

    fn change_start(&mut self, id: &str, f: impl FnOnce(&mut MyStart)) {
        let Some(s) = self.world.starts.iter_mut().find(|s| s.id == id) else { return };
        f(s);
        let s = Box::new(s.clone());
        self.out(Out::SaveStart(s));
    }

    pub(crate) fn rename_start(&mut self, id: &str, name: &str) {
        let name: String = clean_name(name).chars().take(NAME).collect();
        if !name.is_empty() {
            let name = self.free_name_of(&name, &self.start_names(id));
            self.change_start(id, |s| s.name = name);
        }
    }

    pub(crate) fn drop_start(&mut self, id: &str) {
        self.world.starts.retain(|s| s.id != id);
        self.out(Out::DeleteStart(id.into()));
    }
}
