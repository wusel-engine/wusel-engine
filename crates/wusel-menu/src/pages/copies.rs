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
pub struct At {
    /// The way that is chosen on the page `own-copies`.
    way: Option<&'static str>,
    /// What was to be made anew when somebody said yes to that.
    anew: Vec<String>,
    /// The game whose copy cannot be made, for the page `missing`.
    missing: String,
}

impl Menu {
    pub(super) fn copy_name(&self, tag: &str) -> String {
        self.t(&if tag == HD { "own-hd".into() } else { format!("game-{tag}") })
    }

    fn copy_names(&self, rows: &[&OwnCopy]) -> String {
        rows.iter().map(|r| self.copy_name(&r.tag)).collect::<Vec<_>>().join(", ")
    }

    /// Whether there are games of which somebody could have a copy.
    pub(super) fn can_copy(&self) -> bool {
        self.world.own_copies.is_some() && !self.world.have().is_empty()
    }

    /// The ways that make sense now, and the chosen one.
    fn own_ways(&self, c: &OwnCopies) -> (Vec<&'static str>, &'static str) {
        let make = c.rows.iter().any(|r| !r.done);
        let more = c.poorer().next().is_some();
        let drop = c.now.is_none() && c.rows.iter().any(|r| r.done || r.begun > 0);
        let all = c.now.is_none() && self.world.edition.is_some();
        let ways: Vec<_> = [("own-leave", true), ("own-more", more), ("own-make", make), ("own-drop", drop), ("own-all", all)].into_iter().filter(|w| w.1).map(|w| w.0).collect();
        // (somebody comes back to what they have begun)
        let begun = c.now.is_some() || c.rows.iter().any(|r| !r.done && r.begun > 0);
        let usual = match () {
            _ if begun && make => "own-make",
            _ if more => "own-more",
            _ => "own-leave",
        };
        let at = self.at.copies.way.filter(|a| ways.contains(a)).unwrap_or(usual);
        (ways, at)
    }

    /// "82 maps, 18 films, texts in 14 languages"
    fn lacks_what(&self, all: &[&Lacks]) -> String {
        let of = |key: &str, n: fn(&Lacks) -> usize| {
            let n: usize = all.iter().map(|l| n(l)).sum();
            (n > 0).then(|| self.tw(key, &[("n", &n.to_string())]))
        };
        let all = [of("maps-count", |l| l.maps), of("own-films", |l| l.films), of("own-sounds", |l| l.sounds), of("own-pictures", |l| l.pictures), of("own-texts", |l| l.texts), of("own-manuals", |l| l.manuals)];
        all.into_iter().flatten().collect::<Vec<_>>().join(", ")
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
        let (poorer, lacks): (Vec<&OwnCopy>, Vec<&Lacks>) = c.poorer().unzip();
        let (what, added) = (self.lacks_what(&lacks), self.megabytes(lacks.iter().map(|l| l.bytes).sum()));
        let kept = self.megabytes(there.iter().map(|r| if r.done { r.bytes } else { r.begun }).sum());

        let (used, all, poor) = (self.copy_names(&used), self.copy_names(&there), self.copy_names(&poorer));
        // (what is so now has another list of games than what goes)
        let desc = |way: &'static str| {
            let (games, size) = match word(way) {
                "own-stay" => (&used, sum(&wanted)),
                "own-more" => (&poor, added.clone()),
                "own-drop" => (&all, kept.clone()),
                _ => (&all, sum(&wanted)),
            };
            self.tw(&format!("{}-desc", word(way)), &[("folder", &c.folder), ("games", games), ("size", &size), ("what", &what)])
        };
        let item = |way: &&'static str| {
            let note = match *way {
                "own-leave" => self.t(&format!("{}-note", word(way))),
                "own-all" => self.t("own-all-note"),
                "own-more" => added.clone(),
                "own-make" => sum(&c.rows.iter().filter(|r| !r.done).collect::<Vec<_>>()),
                _ => kept.clone(),
            };
            let item = Item::new(self.id(way), &self.t(word(way)));
            Item { help: desc(way).into(), note: note.into(), first: *way == at, ..item }
        };
        let chosen = ways.iter().position(|w| *w == at);
        let items = Items { chosen, ..Items::new("own-ways", ways.iter().map(item).collect()) };

        let mut parts = Vec::new();
        if let Some(why) = &c.failed {
            parts.push(format!("*{}*", plain(&self.tw("own-failed", &[("why", why)]))));
        }
        if c.waits {
            parts.push(format!("*{}*", plain(&self.t("own-waits"))));
        }
        if let (Some((tag, part)), "own-more") = (&c.now, at) {
            parts.push(plain(&self.tw("own-now", &[("name", &self.copy_name(tag)), ("part", &format!("{:.0}", part * 100.0))])));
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
        parts.push(plain(&desc(at)));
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
            None if at == "own-more" => Item { locked: c.looking, ..self.main("own-ok", "own-more-ok", Some(Sign::Check)) },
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
                "own-more" if c.now.is_some() => self.out(Out::Own(OwnStep::Stop)),
                "own-more" if c.looking => {}
                "own-more" => self.out(Out::Own(OwnStep::More)),
                "own-all" => self.open(ui, "edition"),
                "own-drop" => {
                    let sum = c.rows.iter().map(|r| if r.done { r.bytes } else { r.begun }).sum();
                    let text = self.tw("own-drop-text", &[("size", &self.megabytes(sum)), ("folder", &c.folder)]);
                    let q = crate::menu::Question { text, ..self.question("own-drop-ask", "", &["no", "own-drop"]) };
                    self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::Own(OwnStep::Drop)])));
                }
                _ => self.back(ui),
            },
            (What::Press, _) => self.at.copies.way = ways.into_iter().find(|w| *w == name).or(self.at.copies.way),
            _ => {}
        }
    }

    /// Copies of an earlier version are made anew once: asked on the first page, once after each start until that is done.
    pub fn tell_anew(&mut self, ui: &mut Ui) {
        let a = &self.world.anew;
        if self.page() == "start" && self.sheets.is_empty() && !self.world.first && !a.games.is_empty() && !a.begun && !a.told {
            self.world.anew.told = true;
            self.open(ui, "anew");
        }
    }

    pub(crate) fn anew(&self) -> Page {
        let (a, c) = (&self.world.anew, self.world.own_copies.as_ref());
        let now = c.and_then(|c| c.now.as_ref()).filter(|_| a.begun);
        let all = if a.begun || a.games.is_empty() { &self.at.copies.anew } else { &a.games };
        // (they are made in their order: what stands before the one that is made now is done)
        let at = now.and_then(|n| all.iter().position(|t| *t == n.0));
        let done = a.games.is_empty() && !a.begun;
        let row = |(n, t): (usize, &String)| {
            let (key, sign) = match at {
                _ if done => ("bought-done", Some(Sign::Check)),
                Some(at) if n < at => ("bought-done", Some(Sign::Check)),
                Some(at) if n == at => ("setup-runs", None),
                _ => ("bought-waits", None),
            };
            let rank = if t == HD { Rank::Small } else { Rank::Normal };
            Item { rank, badge: badge(t).into(), ..self.state_line(&format!("line:{t}"), &self.copy_name(t), &self.t(key), sign) }
        };
        let mut rows: Vec<Item> = all.iter().enumerate().map(row).collect();
        // (those that nothing can be made from, which are played with no more)
        for g in self.world.games.iter().filter(|g| g.broken && !all.contains(&g.tag)) {
            rows.push(Item { badge: badge(&g.tag).into(), ..self.copy_line(&g.tag) });
        }
        let mut says = Vec::new();
        let bad = |s: &str| format!("*{}*", plain(s));
        if c.is_some_and(|c| c.waits) {
            says.push(bad(&self.t("own-waits")));
        }
        says.extend(a.failed.as_ref().map(|why| bad(&self.tw("own-failed", &[("why", why)]))));
        says.push(plain(&self.t(if done { "anew-done-text" } else { "anew-text" })));
        let later = |key: &str| self.small("anew-later", key, None);
        let act = match () {
            _ if a.begun => {
                let part = now.map_or(0.0, |n| n.1);
                let says = self.tw("bought-bar", &[("part", &super::bought::percent(part))]);
                vec![later("anew-beside"), Item { progress: Some(part), locked: true, name: says.into(), ..self.main("anew-ok", "anew-ok", None) }]
            }
            _ if done => vec![self.main("anew-ok", "settle-ok", None)],
            _ => vec![later("later"), self.main("anew-ok", "anew-ok", None)],
        };
        Page::new("anew", "anew", &self.t(if done { "anew-done" } else { "anew" }))
            .with("rows", Body::Items(Items::new("anew-rows", rows)))
            .with("story", Body::Story { title: "".into(), text: says.join("\n\n").into(), pic: None })
            .with("act", Body::Items(Items::new("anew-act", act)))
            .first(self.id(if a.begun { "anew-later" } else { "anew-ok" }))
    }

    pub(crate) fn on_anew(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let a = &mut self.world.anew;
        match (&e.what, name) {
            (What::Press, "anew-ok") if a.begun => {}
            (What::Press, "anew-ok") if !a.games.is_empty() => {
                (a.begun, a.failed) = (true, None);
                self.at.copies.anew = a.games.clone();
                self.out(Out::Own(OwnStep::Anew));
                self.refresh(ui);
            }
            (What::Press, "anew-ok" | "anew-later") => self.back(ui),
            _ => {}
        }
    }

    // ---- a copy is damaged, and its game is not here ----

    /// Nobody can play with it until the game is here again; the others can be played.
    pub(crate) fn original_missing(&mut self, ui: &mut Ui, t: &str) {
        self.at.copies.missing = t.into();
        // (the way back leads to the other games)
        if self.page() != "games" {
            self.open(ui, "games");
        }
        self.open(ui, "missing");
        self.refresh(ui);
    }

    /// Its copy is whole or gone: there is nothing to say any more.
    fn is_missing(&self) -> Option<GameFiles> {
        Some(self.game_files(&self.at.copies.missing)).filter(|g| g.broken)
    }

    pub(crate) fn missing(&self) -> Page {
        // (nobody comes here without one; then it is about the game most people have)
        let t = if self.at.copies.missing.is_empty() { "s4" } else { &*self.at.copies.missing };
        let g = self.is_missing();
        let line = self.copy_line(t);
        let game = line.name.to_string();
        let text = match &g {
            Some(_) => self.tw("broken-ask", &[("game", &game)]),
            None => self.tw("missing-over", &[("game", &game)]),
        };
        let waits = self.world.own_copies.as_ref().is_some_and(|c| c.waits).then(|| format!("*{}*", plain(&self.t("own-waits"))));
        let text = waits.into_iter().chain([plain(&text)]).collect::<Vec<_>>().join("\n\n");
        let mut act = Vec::new();
        if g.as_ref().is_some_and(|g| g.made) {
            act.push(self.small("drop-copy", "files-drop", None));
        }
        act.push(match g {
            Some(_) => self.main("missing-ok", "files-again", Some(Sign::Search)),
            None => self.main("missing-ok", "settle-ok", None),
        });
        let ways = if g.is_some() { self.ways_to(t) } else { Vec::new() };
        Page::new("missing", "missing", &self.t("broken"))
            .with("rows", Body::Items(Items::new("missing-rows", vec![line])))
            .with("ways", Body::Items(Items::new("missing-ways", ways)))
            .with("story", Body::Story { title: "".into(), text: text.into(), pic: None })
            .with("act", Body::Items(Items::new("missing-act", act)))
            .first(self.id("missing-ok"))
    }

    pub(crate) fn on_missing(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Press, "missing-ok") if self.is_missing().is_some() => self.out(Out::Rescan),
            (What::Press, "missing-ok") => self.back(ui),
            (What::Press, "drop-copy") => {
                let Some(g) = self.is_missing() else { return };
                self.ask_drop(ui, &g);
            }
            (What::Press, _) => _ = self.way_taken(ui, name),
            _ => {}
        }
    }

    /// Whether a copy of ours that nobody can play with shall go, and what goes with it.
    pub(super) fn ask_drop(&mut self, ui: &mut Ui, g: &GameFiles) {
        let Some(folder) = g.folder.as_ref().filter(|_| g.broken && g.made) else { return };
        let game = self.t(&format!("game-{}", g.tag));
        let with: Vec<&str> = match &*g.tag {
            "s4" if self.world.getting.finer == Some(Fetch::Here) => vec!["files-drop-finer"],
            "s2" if self.world.getting.tenth => vec!["files-drop-solid"],
            _ => Vec::new(),
        };
        let text = ["files-drop-text"].into_iter().chain(with).map(|k| self.t(k)).collect::<Vec<_>>().join("\n\n");
        let q = crate::menu::Question { title: self.tw("files-drop-ask", &[("game", &game)]), text, ..self.question("", "", &["files-keep", "delete"]) };
        let gone = Out::Forget(format!("{OWN_COPY}{}", folder.display()));
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![gone])));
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
