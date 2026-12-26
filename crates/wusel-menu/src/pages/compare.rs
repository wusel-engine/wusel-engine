// SPDX-License-Identifier: GPL-3.0-or-later

//! The tribes of a game side by side: what each of them has for the same building or unit. It is the
//! page `numbers` with a table in place of the lines, and shares with it what is chosen and searched.
//! Pressing a value opens it in a sheet, where it can be changed.

use super::numbers::{Line, game_of_numbers};
use crate::{menu::Menu, world::*};
use wusel_input::action::Action;
use wusel_match::{GameId, setup::Tribe};
use wusel_stats::Changes;
use wusel_ui::{
    node::{Column, Len},
    page::*,
};

/// So many tribes stay whatever room there is, which are all of any game. (Names take a second line,
/// or the list goes behind a button, before one of them is missing.)
const STAY: usize = 6;

/// The games whose tribes there are, this one first.
fn homes(n: &Numbers) -> Vec<GameId> {
    let Some(game) = game_of_numbers(n) else { return Vec::new() };
    let mut all = Vec::new();
    for home in n.tribes.iter().map(|t| Tribe { game, number: *t }.home().game) {
        if !all.contains(&home) {
            all.push(home);
        }
    }
    all.sort_by_key(|g| *g != game);
    all
}

impl Menu {
    /// The tribes that stand side by side.
    fn compared(&self, n: &Numbers) -> Vec<Tribe> {
        let (homes, Some(game)) = (homes(n), game_of_numbers(n)) else { return Vec::new() };
        let Some(home) = homes.get(self.at.numbers.peoples).or(homes.first()) else { return Vec::new() };
        n.tribes.iter().map(|t| Tribe { game, number: *t }).filter(|t| t.home().game == *home).collect()
    }

    /// Whether there is something to put side by side: in Settlers II all tribes have the same.
    pub(super) fn can_compare(&self, n: &Numbers) -> bool {
        n.tribes.len() > 1 && n.stats.iter().any(|s| s.tribe.is_some())
    }

    /// "3", and "3 (2)" where it was 2.
    fn compared_text(&self, l: &Line, tribe: u8, c: &Changes) -> String {
        let Some(s) = l.of(tribe) else { return "–".into() };
        let now = self.number_text(s, c.value(s));
        if c.value(s) == s.original { now } else { format!("{now} ({})", self.number_text(s, s.original)) }
    }

    pub(crate) fn compare(&self) -> Page {
        let mut p = Page::new("compare", "numbers", &self.t("compare"));
        let Some(n) = self.numbers_of() else { return p.with("story", self.empty("numbers-none", "numbers-none-text")) };
        let items = self.subject_items(n);
        let (changes, tribes) = (self.changes(&n.tag), self.compared(n));
        match self.chosen_row(&items, &self.at.numbers.list) {
            Some(row) => {
                let mut lines = self.lines(n, &row);
                // what somebody searches for, then what they do not have in common (as the game has it: nothing jumps
                // while somebody changes it)
                let original = |l: &Line, t: &Tribe| l.of(t.number).map(|s| s.original);
                lines.sort_by_key(|l| (!self.is_searched(n, l), tribes.iter().all(|t| original(l, t) == original(l, &tribes[0])), l.is_free()));
                if lines.iter().any(|l| tribes.iter().filter_map(|t| l.of(t.number)).any(|s| changes.value(s) != s.original)) {
                    p = p.note(&self.t("compare-changed"));
                }
                // (a screen held upright has no room for the names beside five tribes: they stand above the values)
                let column = |title: String, w: f32, least: f32, drop: usize| Column { title: title.into(), w: Len::Fill(w), least, align: 0.0, drop: drop as u8, above: w > 1.0 };
                let mut columns = vec![column(self.t("compare-value"), 2.0, 200.0, 0)];
                columns.extend(tribes.iter().enumerate().map(|(i, t)| column(self.tribe_name(*t), 1.0, 90.0, (i + 1).saturating_sub(STAY))));
                let person = |l: &Line| {
                    let s = l.first();
                    let name = self.field_name(n, s);
                    let mut cells = vec![Cell::Press { id: self.id(&format!("about:{}", s.name)), name: name.as_str().into(), help: self.meaning(n, s).into() }];
                    cells.extend(tribes.iter().map(|t| {
                        let text = self.compared_text(l, t.number, &changes);
                        let Some(own) = l.of(t.number) else { return Cell::Note(text.into()) };
                        // (one number for all of them is changed for all of them)
                        let whose = if own.tribe.is_none() { self.t("all-tribes") } else { self.tribe_name(*t) };
                        let help = format!("{whose}, {name}. {}", self.meaning(n, s));
                        Cell::Press { id: self.id(&format!("about:{}/{}", t.number, s.name)), name: text.into(), help: help.into() }
                    }));
                    Person { id: self.id(&format!("line:{}", s.name)), seat: None, who: Who::Nobody, cells, under: None }
                };
                let table = People { id: self.id("compared"), columns, rows: lines.iter().map(person).collect() };
                let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
                // (the list on the same side as on the page before)
                p = p.with("list", Body::Items(items)).with("people", Body::People(table)).first(first);
            }
            None => p = p.with("story", self.empty("no-hits", "no-hits-text")),
        }
        let mut filter = Vec::new();
        let homes = homes(n);
        if homes.len() > 1 {
            let names = homes.iter().map(|g| self.t(&format!("game-{}", tag(*g))).into()).collect();
            let at = self.at.numbers.peoples.min(homes.len() - 1);
            filter.push(Entry::new(self.id("compare:peoples"), &self.t("compare-peoples"), &self.t("compare-peoples-help"), Value::Choice { names, at }));
        }
        filter.push(self.numbers_filter());
        p = p.with("search", self.search("search", &self.at.numbers.list.text, "search"));
        p = p.with("filter", Body::Options(filter.into())).opening("compare:peoples").opening("filter:show");
        p.with("help", Body::Explain(3)).hint(Action::Confirm, &self.t("hint-choose")).hint(Action::Search, &self.t("search"))
    }
}
