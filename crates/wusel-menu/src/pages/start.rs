// SPDX-License-Identifier: GPL-3.0-or-later

//! The start page.

use super::named;
use crate::{menu::Menu, out::Out, words::plain, world::*};
use wusel_match::{GameId, setup::Device};
use wusel_ui::{node::Sign, page::*, ui::{Event, Ui, What}};
use wusel_input::action::Action;

/// The sign of what somebody plays with.
pub(crate) fn device(d: Device) -> Sign {
    match d {
        Device::Mouse => Sign::Mouse,
        Device::Controller => Sign::Pad,
        Device::Touch => Sign::Touch,
    }
}

/// A name on a small button: the first one of several, and no more of it than other buttons have.
fn short(name: &str) -> String {
    const MOST: usize = 10;
    let first = name.split_whitespace().next().unwrap_or_default();
    match first.chars().count() {
        0..=MOST => first.into(),
        _ => format!("{}…", first.chars().take(MOST - 1).collect::<String>()),
    }
}

impl Menu {
    /// How the last match looked when it was left.
    pub(crate) fn last_picture(&self) -> Option<wusel_ui::draw::Pic> {
        let last = self.last()?;
        let save = self.world.saves.iter().find(|s| last.save.as_ref() == Some(&s.id))?;
        self.pic(save.picture.clone()?)
    }

    pub(crate) fn start(&self) -> Page {
        if let Some(g) = self.world.only {
            return self.start_of(g);
        }
        if !self.world.painted {
            return self.start_plain();
        }
        // (the houses of a painted place: see `World::painted`)
        let (w, can) = (&self.world, &self.world.can);
        let mut main = Vec::new();
        if let Some(last) = self.last() {
            let pic = self.last_picture();
            let note = Menu::line(&[&last.title, &last.note]);
            main.push(Item { note: note.into(), pic, ..self.button("continue", "continue", Some(Sign::Right), Rank::Main) });
        }
        if w.have().is_empty() {
            // nothing can be played before
            let (note, help) = (self.t("files-missing"), plain(&self.t("files-how")));
            main.push(Item { note: note.into(), help: help.into(), ..self.button("files", "files", Some(Sign::Search), Rank::Main) });
        }
        main.push(self.button("campaigns", "campaigns", Some(Sign::Flag), Rank::Main));
        main.push(self.button("free", "free", Some(Sign::Globe), Rank::Main));
        main.extend(self.test_match(Rank::Main));
        if can.ranked {
            main.push(self.button("ranked", "ranked", Some(Sign::Star), Rank::Main));
        }
        if let Some(i) = main.first_mut() {
            i.first = true;
        }
        // what everybody needs; everything else is one page further
        let mut more = Vec::new();
        if !self.all_lessons().is_empty() {
            // (whoever has not played yet begins with them)
            let help = if self.last().is_none() { "tutorial-new" } else { "original-tutorial-help" };
            more.push(Item { help: self.t(help).into(), ..self.small("tutorial", "original-tutorial", Some(Sign::House)) });
        }
        if can.lan || can.public || can.code {
            more.push(self.small("online", "online", Some(Sign::Globe)));
        }
        more.push(self.small("saves", "saves", Some(Sign::Save)));
        more.push(self.small("options", "options", Some(Sign::Gear)));
        // alone nobody needs to see who is here: a small button with the own name leads there
        // (unless there shall always be a place for somebody else)
        let alone = w.people.len() < 2 && !w.together() && !self.keeps_places();
        if alone {
            let me = self.small("people", "people", Some(Sign::Person));
            more.push(match w.people.first().filter(|p| !p.name.trim().is_empty()) {
                Some(p) => named(me, &short(&p.name)),
                None => me,
            });
        }
        let aside: Vec<Item> = self.seldom().into_iter().map(|i| Item { rank: Rank::Small, ..i }).collect();
        let names: Vec<&str> = aside.iter().map(|i| &*i.name).collect();
        more.push(Item { help: names.join(" · ").into(), ..self.small("extras", "extras", Some(Sign::Menu)) });
        if can.quit {
            more.push(self.small("quit", "quit", Some(Sign::Cross)));
        }
        let mut p = Page::new("start", "start", &self.t("name"))
            .with("main", Body::Items(Items::new("start-main", main)));
        if !alone {
            p = p.with("people", Body::Party(self.party()));
        }
        p.aside = aside;
        if let Some(n) = self.start_news() {
            p = p.with("news", self.small_items("start-news", vec![n]));
        }
        p.with("more", self.small_items("start-more", more))
            .with("help", Body::Explain(2))
            .hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// For whoever looks for mistakes: computer players against each other.
    pub(crate) fn test_match(&self, rank: Rank) -> Option<Item> {
        let there = self.world.can.test_match && self.can_key();
        there.then(|| self.button("test-match", "test-match", Some(Sign::Computer), rank))
    }

    /// For now: watch a computer player that builds by a plan.
    pub(crate) fn showcase(&self, rank: Rank) -> Option<Item> {
        let there = self.world.have().contains(&GameId::S4) && self.can_key();
        there.then(|| self.button("showcase", "showcase", Some(Sign::Computer), rank))
    }

    /// A new version came while somebody was here, or this one is new. (One that was there at the start
    /// comes by itself the next time, and nobody has to do anything about it.) Whoever was asked nothing
    /// at their first start reads here first that the program does some things by itself.
    pub(crate) fn start_news(&self) -> Option<Item> {
        let w = &self.world;
        let doings = || self.at.by_itself.then(|| self.to_own_doings()).flatten();
        if let Some(way) = doings().filter(|_| w.first) {
            return Some(way);
        }
        if w.report.crashed {
            return Some(Item { help: self.t("report-crashed-help").into(), ..named(self.small("report", "report", Some(Sign::Flag)), &self.t("report-crashed")) });
        }
        let text = match &w.update {
            Update::Ready(v) if w.is_new() => self.tw("news-update", &[("version", v)]),
            Update::There(v) if w.is_new() => self.tw("news-there", &[("version", v)]),
            Update::Closed(v) => self.tw("news-there", &[("version", v)]),
            // (once for each version)
            Update::Full(v, _) if w.update_came => self.tw("news-there", &[("version", v)]),
            _ if w.is_unread() => self.tw("news-unread", &[("version", &w.version)]),
            _ => return doings(),
        };
        Some(named(self.small("news", "news", Some(Sign::Star)), &text))
    }

    /// The ways that are not needed for playing.
    pub(super) fn seldom(&self) -> Vec<Item> {
        let (w, can) = (&self.world, &self.world.can);
        let way = |name: &str, sign| self.button(name, name, Some(sign), Rank::Normal);
        let mut all = vec![way("replays", Sign::Play)];
        if can.editor {
            all.push(way("editor", Sign::Plus));
        }
        all.push(way("sources", Sign::Layers));
        if can.minds {
            all.push(way("minds", Sign::Computer));
        }
        if !w.have().is_empty() {
            all.push(way("chains", Sign::House));
        }
        if self.has_book() {
            all.push(way("book", Sign::Ask));
        }
        if !w.honours.is_empty() {
            all.push(way("honours", Sign::Star));
        }
        if let Some((name, help)) = &w.extra {
            all.push(Item { help: help.as_str().into(), ..named(way("extra", Sign::Globe), name) });
        }
        all.push(way("discord", Sign::Talk));
        all.push(way("report", Sign::Flag));
        all.push(way("credits", Sign::Person));
        // (the first page has no room for one more on a handheld; the one of Settlers IV has)
        all.extend(self.showcase(Rank::Normal));
        all
    }

    /// Everything the start page leads to and has no room for.
    pub(crate) fn extras(&self) -> Page {
        if let Some(g) = self.world.only {
            return self.support_page(g);
        }
        Page::new("extras", "extras", &self.t("extras"))
            .with("main", Body::Items(Items::new("extras-main", self.seldom())))
            .with("help", Body::Explain(2))
            .first("replays")
            .hint(Action::Confirm, &self.t("hint-choose"))
    }

    pub(crate) fn on_start(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if let Some(key) = name.strip_prefix("opt:") {
            return self.turn_option(ui, key, &e.what);
        }
        if e.what != What::Press {
            return;
        }
        // (whoever goes on from here has seen what there was to see)
        if self.at.by_itself && self.world.first && name != "quit" {
            self.first_done();
        }
        match name {
            "continue" => self.out_alone(ui, Out::Continue),
            "extra" => self.out(Out::Extra),
            "report" => self.out(Out::AskReport),
            "which-version" => self.open(ui, "news"),
            "intro" => {
                if let Some(g) = self.world.only {
                    self.out(Out::Intro(g));
                }
            }
            "manual" => {
                if let Some(g) = self.world.only {
                    self.out(Out::Manual(g));
                }
            }
            "tutorial" => self.open_lessons(ui),
            "quit" => self.back(ui),
            "test-match" => self.open_test_match(ui),
            "showcase" => self.open_showcase(ui),
            "campaigns" => self.open_campaigns(ui),
            "single" => self.open_single(ui, e.seat, true),
            "generator" => self.open_random(ui),
            _ if name.starts_with("person:") || name.starts_with("house:") => self.open(ui, "people"),
            _ => _ = self.follow(ui, e, name),
        }
    }
}
