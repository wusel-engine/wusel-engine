// SPDX-License-Identifier: GPL-3.0-or-later

//! One's own edition: the program, the games, maps, settings and savegames together in one folder
//! or one file, and from there onto a computer. For those who look for it: the way there is in the
//! general options and on the page `own-copies`.

use crate::{
    menu::Menu,
    out::{EditionStep, Out},
    words::plain,
    world::*,
};
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Ui, What},
};

const BACK: &str = "edition-back";
const ZIP: &str = "edition-zip";

#[derive(Default)]
pub struct At(Option<&'static str>);

impl Menu {
    /// The ways and the chosen one. Whoever runs it from such a folder wants to bring it home first.
    fn edition_ways(&self, e: &Edition) -> (Vec<&'static str>, &'static str) {
        let ways: Vec<_> = [(BACK, e.back.is_some()), ("edition-folder", true), (ZIP, true)].into_iter().filter(|w| w.1).map(|w| w.0).collect();
        let at = self.at.edition.0.filter(|a| ways.contains(a)).unwrap_or(ways[0]);
        (ways, at)
    }

    fn edition_part(&self, tag: &str) -> String {
        match tag {
            "program" | "fetched" | "settings" | "saves" => self.t(&format!("edition-{tag}")),
            _ => self.copy_name(tag),
        }
    }

    pub(crate) fn edition(&self) -> Page {
        let none = Edition::default();
        let e = self.world.edition.as_ref().unwrap_or(&none);
        let (ways, at) = self.edition_ways(e);
        let folder = if at == BACK { e.back.as_deref().unwrap_or_default() } else { &e.folder };
        let (all, free) = (self.megabytes(e.bytes()), e.free.map(|b| self.megabytes(b)).unwrap_or_default());
        let with = [("folder", folder), ("size", &all), ("free", &free)];
        let of = |key: &str| self.tw(key, &with);
        let item = |way: &&'static str| {
            let item = Item::new(self.id(way), &self.t(way));
            Item { help: of(&format!("{way}-desc")).into(), note: self.t(&format!("{way}-note")).into(), first: *way == at, ..item }
        };
        let items = Items { chosen: ways.iter().position(|w| *w == at), ..Items::new("edition-ways", ways.iter().map(item).collect()) };

        let mut parts = Vec::new();
        if let Some(why) = &e.failed {
            parts.push(format!("*{}*", plain(&self.tw("own-failed", &[("why", why)]))));
        }
        parts.push(match e.part {
            Some(part) => plain(&self.tw("edition-now", &[("part", &format!("{:.0}", part * 100.0))])),
            _ if e.looking => plain(&self.t("own-looking")),
            _ if e.done.is_some() => {
                let place = e.done.as_ref().map(|d| d.display().to_string()).unwrap_or_default();
                plain(&self.tw("edition-done", &[("folder", &place)]))
            }
            _ if at == BACK || e.folder.is_empty() || e.free.is_none() => plain(&of("edition-size")),
            _ if at != ZIP && e.is_full() => format!("*{}*", plain(&of("own-no-room"))),
            _ => plain(&of("own-room")),
        });
        parts.push(plain(&of(&format!("{at}-desc"))));
        if at != BACK {
            parts.push(plain(&self.t("edition-for-you")));
        }
        let story = Body::Story { title: self.t("edition-what").into(), text: parts.join("\n\n").into(), pic: None };

        let mut rules = Vec::new();
        if at != BACK {
            let shown = if e.folder.is_empty() { self.t("edition-choose") } else { super::setup::short(&e.folder) };
            rules.push(Entry { off: e.part.is_some(), ..Entry::new(self.id("edition-where"), &self.t("setup-folder"), &self.t("edition-where-desc"), Value::Press(shown.into())) });
        }
        rules.extend(e.rows.iter().map(|r| {
            let name = self.edition_part(&r.tag);
            let size = self.megabytes(r.bytes);
            let title = self.tw("own-game", &[("name", &name), ("size", &size)]);
            let help = match r.tag.as_str() {
                "program" | "fetched" | "settings" | "saves" => self.t(&format!("edition-{}-desc", r.tag)),
                _ => self.tw("own-game-desc", &[("name", &name), ("size", &size)]),
            };
            Entry { off: e.part.is_some(), ..Entry::new(self.id(&format!("edition:{}", r.tag)), &title, &help, Value::Switch(r.on)) }
        }));

        let ok = match e.part {
            Some(_) => Item { progress: e.part, ..self.main("edition-ok", "stop-loading", Some(Sign::Cross)) },
            None if at != BACK && e.folder.is_empty() => self.main("edition-ok", "edition-choose-ok", Some(Sign::Search)),
            None => Item { locked: !self.edition_can(e, at), ..self.main("edition-ok", &format!("{at}-ok"), Some(Sign::Check)) },
        };
        let mut act = vec![ok];
        if e.done.is_some() && e.part.is_none() {
            act.push(self.small("edition-show", "show-folder", None));
        }
        Page::new("edition", "edition", &self.t("edition"))
            .with("main", Body::Items(items))
            .with("story", story)
            .with("rules", Body::Options(rules.into()))
            .with("act", Body::Items(Items::new("edition-act", act)))
            .with("help", Body::Explain(3))
            .first("edition-ok")
    }

    fn edition_can(&self, e: &Edition, at: &str) -> bool {
        // (a ZIP file is smaller than what is in it: nobody knows how much)
        !e.looking && e.part.is_none() && e.rows.iter().any(|r| r.on) && (at != "edition-folder" || !e.is_full())
    }

    pub(crate) fn on_edition(&mut self, _ui: &mut Ui, ev: &Event, name: &str) {
        let Some(e) = self.world.edition.clone() else { return };
        let (ways, at) = self.edition_ways(&e);
        let step = match (&ev.what, name) {
            (What::Switch(on), _) if name.starts_with("edition:") => return self.want_part(&name["edition:".len()..], *on),
            (What::Press, "edition-ok") if e.part.is_some() => EditionStep::Stop,
            (What::Press, "edition-ok") if at != BACK && e.folder.is_empty() => EditionStep::Choose,
            (What::Press, "edition-ok") if !self.edition_can(&e, at) => return,
            (What::Press, "edition-ok") if at == BACK => EditionStep::Settle,
            (What::Press, "edition-ok") => EditionStep::Make { zip: at == ZIP },
            (What::Press, "edition-where") => EditionStep::Choose,
            (What::Press, "edition-show") => return e.done.into_iter().for_each(|d| self.out(Out::ShowFolder(d))),
            (What::Press, _) if e.part.is_none() => {
                self.at.edition.0 = ways.into_iter().find(|w| *w == name).or(self.at.edition.0);
                // (what was made is said once)
                return self.world.edition.iter_mut().for_each(|e| (e.done, e.failed) = (None, None));
            }
            _ => return,
        };
        self.out(Out::Edition(step));
    }

    /// The graphics of the community are nothing without IV.
    fn want_part(&mut self, tag: &str, on: bool) {
        for r in self.world.edition.iter_mut().flat_map(|e| &mut e.rows) {
            if r.tag == tag || on && tag == "hd" && r.tag == "s4" || !on && tag == "s4" && r.tag == "hd" {
                r.on = on;
            }
        }
        self.world.edition.iter_mut().for_each(|e| e.done = None);
    }
}
