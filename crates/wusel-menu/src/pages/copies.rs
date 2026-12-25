// SPDX-License-Identifier: GPL-3.0-or-later

//! Copies of the games in a folder of ours: nobody needs them, so nothing is copied until
//! somebody says so. What it needs, what is free, how far it is, and the way back.

use crate::{
    menu::{Menu, Over, Then},
    out::{Out, OwnStep},
    words::plain,
    world::*,
};
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

/// The graphics that the community has made for IV, among the games.
const HD: &str = "hd";

#[derive(Default)]
pub struct At(Option<&'static str>);

impl Menu {
    pub(super) fn copy_name(&self, tag: &str) -> String {
        self.t(&if tag == HD { "own-hd".into() } else { format!("game-{tag}") })
    }

    fn copy_names(&self, rows: &[&OwnCopy]) -> String {
        rows.iter().map(|r| self.copy_name(&r.tag)).collect::<Vec<_>>().join(", ")
    }

    /// The ways that make sense now, and the chosen one.
    fn own_ways(&self, c: &OwnCopies) -> (Vec<&'static str>, &'static str) {
        let make = c.rows.iter().any(|r| !r.done);
        let drop = c.now.is_none() && c.rows.iter().any(|r| r.done || r.begun > 0);
        let all = c.now.is_none() && self.world.edition.is_some();
        let ways: Vec<_> = [("own-leave", true), ("own-make", make), ("own-drop", drop), ("own-all", all)].into_iter().filter(|w| w.1).map(|w| w.0).collect();
        // (somebody comes back to what they have begun)
        let begun = c.now.is_some() || c.rows.iter().any(|r| !r.done && r.begun > 0);
        let usual = if begun && make { "own-make" } else { "own-leave" };
        let at = self.at.copies.0.filter(|a| ways.contains(a)).unwrap_or(usual);
        (ways, at)
    }

    pub(crate) fn own_copies(&self) -> Page {
        let none = OwnCopies::default();
        let c = self.world.own_copies.as_ref().unwrap_or(&none);
        let (ways, at) = self.own_ways(c);
        let sum = |rows: &[&OwnCopy]| self.megabytes(rows.iter().map(|r| r.left()).sum());
        let wanted: Vec<&OwnCopy> = c.wanted().collect();
        let there: Vec<&OwnCopy> = c.rows.iter().filter(|r| r.done || r.begun > 0).collect();
        let used: Vec<&OwnCopy> = c.rows.iter().filter(|r| r.used).collect();
        // (what is so now has two names)
        let word = |way: &'static str| if way == "own-leave" && !used.is_empty() { "own-stay" } else { way };
        let kept = self.megabytes(there.iter().map(|r| if r.done { r.bytes } else { r.begun }).sum());

        let with = [("folder", c.folder.clone()), ("games", self.copy_names(if word(at) == "own-stay" { &used } else { &there })), ("size", if at == "own-drop" { kept.clone() } else { sum(&wanted) })];
        let with: Vec<(&str, &str)> = with.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let item = |way: &&'static str| {
            let note = match *way {
                "own-leave" => self.t(&format!("{}-note", word(way))),
                "own-all" => self.t("own-all-note"),
                "own-make" => sum(&c.rows.iter().filter(|r| !r.done).collect::<Vec<_>>()),
                _ => kept.clone(),
            };
            let item = Item::new(self.id(way), &self.t(word(way)));
            Item { help: self.tw(&format!("{}-desc", word(way)), &with).into(), note: note.into(), first: *way == at, ..item }
        };
        let chosen = ways.iter().position(|w| *w == at);
        let items = Items { chosen, ..Items::new("own-ways", ways.iter().map(item).collect()) };

        let mut parts = Vec::new();
        if let Some(why) = &c.failed {
            parts.push(format!("*{}*", plain(&self.tw("own-failed", &[("why", why)]))));
        }
        if at == "own-make" {
            let free = c.free.map(|b| self.megabytes(b));
            let line = |key: &str, free: &str| self.tw(key, &[("size", &sum(&wanted)), ("free", free), ("folder", &c.folder)]);
            let begun: u64 = wanted.iter().map(|r| r.begun).sum();
            match (&c.now, free) {
                (Some((tag, part)), _) => parts.push(plain(&self.tw("own-now", &[("name", &self.copy_name(tag)), ("part", &format!("{:.0}", part * 100.0))]))),
                _ if c.looking => parts.push(plain(&self.t("own-looking"))),
                (None, Some(free)) if c.is_full() => parts.push(format!("*{}*", plain(&line("own-no-room", &free)))),
                (None, Some(free)) => parts.push(plain(&line("own-room", &free))),
                _ => {}
            }
            if begun > 0 && c.now.is_none() {
                parts.push(plain(&self.tw("own-begun", &[("size", &self.megabytes(begun))])));
            }
        }
        // (after what counts now: some looks show only a few lines at once)
        parts.push(plain(&self.tw(&format!("{}-desc", word(at)), &with)));
        let gone: Vec<&OwnCopy> = there.iter().filter(|r| r.gone).copied().collect();
        if at == "own-drop" && !gone.is_empty() {
            parts.push(format!("*{}*", plain(&self.tw("own-gone", &[("games", &self.copy_names(&gone))]))));
        }
        let story = Body::Story { title: self.t("own-how").into(), text: parts.join("\n\n").into(), pic: None };

        let ok = match &c.now {
            _ if at == "own-leave" => self.main("own-ok", "own-leave-ok", Some(Sign::Check)),
            _ if at == "own-all" => self.main("own-ok", "own-all-ok", None),
            _ if at == "own-drop" => self.main("own-ok", "own-drop-ok", Some(Sign::Cross)),
            Some((_, part)) => Item { progress: Some(*part), ..self.main("own-ok", "stop-loading", Some(Sign::Cross)) },
            None => {
                let begun = wanted.iter().any(|r| r.begun > 0);
                Item { locked: !c.can_begin(), ..self.main("own-ok", if begun { "own-go-on" } else { "own-make-ok" }, Some(Sign::Check)) }
            }
        };
        let mut p = Page::new("own-copies", "own-copies", &self.t("own-copies")).with("main", Body::Items(items)).with("story", story);
        if at == "own-make" {
            let row = |r: &OwnCopy| {
                let (name, size) = (self.copy_name(&r.tag), self.megabytes(r.bytes));
                let of = |key: &str| self.tw(key, &[("name", &name), ("size", &size)]);
                Entry { off: c.now.is_some(), ..Entry::new(self.id(&format!("own:{}", r.tag)), &of("own-game"), &of("own-game-desc"), Value::Switch(r.on)) }
            };
            p = p.with("rules", Body::Options(c.rows.iter().filter(|r| !r.done).map(row).collect::<Vec<_>>().into()));
        }
        p.with("act", Body::Items(Items::new("own-act", vec![ok]))).with("help", Body::Explain(3)).first("own-ok")
    }

    pub(crate) fn on_own_copies(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let Some(c) = self.world.own_copies.clone() else { return };
        let (ways, at) = self.own_ways(&c);
        match (&e.what, name) {
            (What::Switch(on), _) if name.starts_with("own:") => self.want_copy(&name[4..], *on),
            (What::Press, "own-ok") => match at {
                "own-make" => {
                    if c.now.is_some() {
                        self.out(Out::Own(OwnStep::Stop));
                    } else if c.can_begin() {
                        self.out(Out::Own(OwnStep::Make));
                    }
                }
                "own-all" => self.open(ui, "edition"),
                "own-drop" => {
                    let sum = c.rows.iter().map(|r| if r.done { r.bytes } else { r.begun }).sum();
                    let text = self.tw("own-drop-text", &[("size", &self.megabytes(sum)), ("folder", &c.folder)]);
                    let q = crate::menu::Question { text, ..self.question("own-drop-ask", "", &["no", "own-drop"]) };
                    self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::Own(OwnStep::Drop)])));
                }
                _ => self.back(ui),
            },
            (What::Press, _) => self.at.copies.0 = ways.into_iter().find(|w| *w == name).or(self.at.copies.0),
            _ => {}
        }
    }

    /// The graphics lie in the copy of the game: there is none without it.
    fn want_copy(&mut self, tag: &str, on: bool) {
        for r in self.world.own_copies.iter_mut().flat_map(|c| &mut c.rows).filter(|r| !r.done) {
            if r.tag == tag || on && tag == HD && r.tag == "s4" || !on && tag == "s4" && r.tag == HD {
                r.on = on;
            }
        }
    }
}
