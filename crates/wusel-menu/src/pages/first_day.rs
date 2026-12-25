// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything as on the first day: what goes is ticked, nothing is deleted, and what went before can
//! be brought back.

use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
};
use std::collections::BTreeSet;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

/// The part that is ticked when the page opens.
const SETTINGS: &str = "settings";

impl Menu {
    /// The way to this page, at the end of the program's own options. Over a match there is none: the
    /// program has to start again.
    pub(crate) fn first_day_entry(&self) -> Option<Entry> {
        let shown = self.world.over.is_none() && !self.world.first_day.parts.is_empty();
        shown.then(|| Entry::new(self.id("first-day"), &self.t("first-day"), &self.t("first-day-help"), Value::Press(self.t("option-show").into())))
    }

    /// Before the page opens.
    pub(crate) fn start_first_day(&mut self) {
        self.at.first_day = BTreeSet::from([SETTINGS.to_string()]);
        self.out(Out::CountParts);
    }

    /// The parts with these names, in words.
    fn part_names<'a>(&self, parts: impl Iterator<Item = &'a String>) -> String {
        parts.map(|p| self.t(&format!("part-{p}"))).collect::<Vec<_>>().join(", ")
    }

    pub(crate) fn first_day(&self) -> Page {
        let (ticked, w) = (&self.at.first_day, &self.world.first_day);
        let part = |(name, count): &(String, usize)| {
            let (key, on) = (format!("part-{name}"), ticked.contains(name));
            let title = if *count > 0 { format!("{} ({count})", self.t(&key)) } else { self.t(&key) };
            let help = self.t(if name == SETTINGS { "part-settings-help" } else { "part-help" });
            Entry::new(self.id(&key), &title, &help, Value::Switch(on))
        };
        let mut entries: Vec<Entry> = w.parts.iter().map(part).collect();
        let first = entries.first().map(|e| e.id).unwrap_or_default();
        if !w.before.is_empty() {
            entries.push(Entry::new(self.id("head:before"), &self.t("first-day-before"), "", Value::Head));
        }
        entries.extend(w.before.iter().map(|b| {
            let name = format!("{}: {}", b.when, self.part_names(b.parts.iter()));
            Entry::new(self.id(&format!("before:{}", b.id)), &name, &self.t("first-day-back-help"), Value::Press(self.t("preset-restore").into()))
        }));
        let none = ticked.is_empty();
        let mut reset = self.small("reset", "reset", Some(Sign::Undo));
        reset.locked = none;
        reset.help = self.t(if none { "presets-mark-some" } else { "first-day-help" }).into();
        Page { told: Some(self.told("first-day-idle", [].into())), ..Page::new("first-day", "first-day", &self.t("first-day-title")) }
            .with("main", Body::Options(entries.into()))
            .with("act", self.small_items("first-day-act", vec![reset]))
            .first(first)
    }

    pub(crate) fn on_first_day(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Switch(on), _) if name.starts_with("part-") => {
                let part = name[5..].to_string();
                if *on { _ = self.at.first_day.insert(part) } else { _ = self.at.first_day.remove(&part) }
            }
            (What::Press, "reset") if !self.at.first_day.is_empty() => {
                let all = || self.world.first_day.parts.iter().map(|p| &p.0);
                let goes: Vec<String> = all().filter(|p| self.at.first_day.contains(*p)).cloned().collect();
                let stays = all().filter(|p| !goes.contains(p));
                let (goes_named, stays) = (self.part_names(goes.iter()), self.part_names(stays));
                let always = self.t("first-day-always");
                let stays = if stays.is_empty() { always } else { format!("{stays}, {always}") };
                let text = [
                    self.tw("first-day-goes", &[("names", &goes_named)]),
                    self.tw("first-day-stays", &[("names", &stays)]),
                    self.t("first-day-again"),
                ];
                let q = Question { text: text.join("\n\n"), ..self.question("first-day", "", &["no", "reset"]) };
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::FirstDay(goes)])));
            }
            (What::Press, _) if name.starts_with("before:") => {
                let Some(b) = self.world.first_day.before.iter().find(|b| b.id == name[7..]).cloned() else { return };
                let text = [self.tw("first-day-comes", &[("names", &self.part_names(b.parts.iter()))]), self.t("first-day-back-help"), self.t("first-day-again")];
                let q = Question { text: text.join("\n\n"), ..self.question("first-day-before", "", &["no", "preset-restore"]) };
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::BringBack(b.id)])));
            }
            _ => {}
        }
    }
}
