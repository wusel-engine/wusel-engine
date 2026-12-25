// SPDX-License-Identifier: GPL-3.0-or-later

//! The start page.

use super::named;
use crate::{menu::Menu, out::Out, words::plain, world::*};
use wusel_match::setup::Device;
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

impl Menu {
    pub(crate) fn start(&self) -> Page {
        if let Some(g) = self.world.only {
            return self.start_of(g);
        }
        let (w, can) = (&self.world, &self.world.can);
        let mut main = Vec::new();
        if let Some(last) = &w.last {
            let save = w.saves.iter().find(|s| last.save.as_ref() == Some(&s.id));
            let pic = save.and_then(|s| self.pic(s.picture.clone()?));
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
        if can.ranked {
            main.push(self.button("ranked", "ranked", Some(Sign::Star), Rank::Main));
        }
        if let Some(i) = main.first_mut() {
            i.first = true;
        }
        let mut more = Vec::new();
        if can.lan || can.public || can.code {
            more.push(self.small("online", "online", Some(Sign::Globe)));
        }
        more.push(self.small("saves", "saves", None));
        more.push(self.small("replays", "replays", None));
        if can.editor {
            more.push(self.small("editor", "editor", Some(Sign::Plus)));
        }
        if can.community {
            more.push(self.small("library", "library", None));
        }
        if can.minds {
            more.push(self.small("minds", "minds", Some(Sign::Computer)));
        }
        if !w.have().is_empty() {
            more.push(self.small("chains", "chains", None));
        }
        if self.has_book() {
            more.push(self.small("book", "book", None));
        }
        more.push(self.small("options", "options", Some(Sign::Gear)));
        if !w.honours.is_empty() {
            more.push(self.small("honours", "honours", Some(Sign::Star)));
        }
        if let Some((name, help)) = &w.extra {
            more.push(Item { help: help.as_str().into(), ..named(self.small("extra", "extra", None), name) });
        }
        more.push(self.small("credits", "credits", None));
        if can.quit {
            more.push(self.small("quit", "quit", Some(Sign::Cross)));
        }
        let mut p = Page::new("start", "start", &self.t("name"))
            .with("main", Body::Items(Items::new("start-main", main)))
            .with("people", Body::Party(self.party()));
        if let Some(n) = self.start_news() {
            p = p.with("news", self.small_items("start-news", vec![n]));
        }
        p.with("more", self.small_items("start-more", more))
            .with("help", Body::Explain(2))
            .hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// There is a new version, or this one is new.
    pub(crate) fn start_news(&self) -> Option<Item> {
        let w = &self.world;
        let text = match &w.update {
            Update::Ready(v) => self.tw("news-update", &[("version", v)]),
            _ if w.news.iter().any(|n| n.new) => self.tw("news-new", &[("version", &w.version)]),
            _ => return None,
        };
        Some(named(self.small("news", "news", Some(Sign::Star)), &text))
    }

    pub(crate) fn on_start(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if e.what != What::Press {
            return;
        }
        match name {
            "continue" => self.out_alone(ui, Out::Continue),
            "extra" => self.out(Out::Extra),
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
            "guests" => {
                let on = self.world.has_guests();
                self.set_option(ui, "guests", (!on).into());
                // (the button was in a sheet that is closed now)
                let text = self.t(if on { "guests-gone" } else { "guests-here" });
                ui.notify(&text, 4.0);
            }
            "tutorial" => self.open_lessons(ui),
            "quit" => self.back(ui),
            "campaigns" => self.open_campaigns(ui),
            "single" => self.open_single(ui, e.seat, true),
            "generator" => {
                self.at.generator.for_editor = false;
                self.open(ui, "generator");
                if let Some(g) = self.world.only {
                    self.generator_for(g);
                }
            }
            _ if name.starts_with("pack:") => self.open_pack(ui, name["pack:".len()..].parse().unwrap_or(0)),
            _ if name.starts_with("campaign:") => self.open_campaign(ui, &name["campaign:".len()..]),
            _ if name.starts_with("person:") || name.starts_with("house:") => self.open(ui, "people"),
            _ => _ = self.follow(ui, e, name),
        }
    }
}
