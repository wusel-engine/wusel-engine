// SPDX-License-Identifier: GPL-3.0-or-later

//! Computer players that people made in the game: the list. What one of them
//! is made of, and changing it, belongs to a page from outside
//! ([`Insert`](crate::Insert)).

use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
    words::plain,
    world::*,
};
use wusel_input::action::Action;
use wusel_match::ai::{Cheat, Computer, Head};
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

impl Menu {
    fn mind_items(&self) -> Items {
        self.kept("mind-list", &self.at.minds, || {
            let shown = |m: &&Mind| Menu::fits(&self.at.minds.text, &[&m.name, &m.author, &m.text]);
            let make = |m: &Mind| {
                let mut games: Vec<_> = m.tribes.iter().map(|t| t.game).collect();
                games.sort();
                games.dedup();
                let by = if m.author.is_empty() { String::new() } else { self.tw("by", &[("name", &m.author)]) };
                let [cheats, bonus] = self.cheat_words(m.cheats.iter().map(|c| c.1));
                Item {
                    sign: Some(Sign::Computer),
                    badge: games.first().map_or("", |g| badge(tag(*g))).into(),
                    note: Menu::line(&[&by, &cheats, &bonus]).into(),
                    ..Item::new(self.id(&format!("mind:{}", m.id)), &m.name)
                }
            };
            self.world.minds.iter().filter(shown).map(make).collect()
        })
    }

    fn mind_named(&self, name: &str) -> Option<&Mind> {
        let id = name.strip_prefix("mind:")?;
        self.world.minds.iter().find(|m| m.id == id)
    }

    /// Text, author, cheats and tribes of a computer player.
    fn mind_text(&self, m: &Mind) -> String {
        let mut text = Vec::new();
        if !m.author.is_empty() {
            text.push(plain(&self.tw("by", &[("name", &m.author)])));
        }
        if !m.text.is_empty() {
            text.push(plain(&m.text));
        }
        let mut cheats: Vec<Cheat> = m.cheats.iter().map(|c| c.1).collect();
        cheats.sort();
        cheats.dedup();
        text.push(self.cheat_text(&cheats, None));
        let mut tribes: Vec<String> = Vec::new();
        for name in m.tribes.iter().map(|t| self.tribe_name(*t)) {
            // (there are Romans in several games)
            if !tribes.contains(&name) {
                tribes.push(name);
            }
        }
        if !tribes.is_empty() {
            text.push(plain(&self.tw("mind-tribes", &[("names", &tribes.join(", "))])));
        }
        text.join("\n\n")
    }

    /// What it may do, in plain words: how it cheats, what is normal for a computer player (without a
    /// heading), and its bonus. Only what there is. `head`: what it has more at the start, if that is known.
    fn cheat_groups(&self, cheats: &[Cheat], head: Option<Head>) -> Vec<(String, Vec<String>)> {
        let words = |c: &Cheat| match head.filter(|_| *c == Cheat::Start) {
            Some(h) => {
                let more = [("goods", h.goods), ("people", h.people), ("soldiers", h.soldiers)].map(|(k, n)| (k, n.to_string()));
                // (at the lowest level there are no soldiers)
                let key = if h.soldiers > 0 { "cheat-start-with" } else { "cheat-start-with-people" };
                self.tw(key, &more.each_ref().map(|(k, n)| (*k, n.as_str())))
            }
            None => self.t(&format!("cheat-{}", c.name())),
        };
        let group = |name: String, of: fn(Cheat) -> bool| (name, cheats.iter().filter(|c| of(**c)).map(words).collect::<Vec<_>>());
        let groups = [
            group(self.t("cheats-so"), Cheat::is_cheating),
            group(String::new(), |c| !c.is_cheating() && !c.is_bonus()),
            group(self.t("bonus-so"), Cheat::is_bonus),
        ];
        groups.into_iter().filter(|g| !g.1.is_empty()).collect()
    }

    /// The same for a story: a line for each. Whoever does not cheat is said not to.
    pub(crate) fn cheat_text(&self, cheats: &[Cheat], head: Option<Head>) -> String {
        let mut text = Vec::new();
        if !cheats.iter().any(|c| c.is_cheating()) {
            text.push(plain(&self.t("cheats-not")));
        }
        for (name, lines) in self.cheat_groups(cheats, head) {
            let lines = lines.iter().map(|l| format!("• {}", plain(l)));
            let name = (!name.is_empty()).then(|| format!("*{}*", plain(&name)));
            text.push(name.into_iter().chain(lines).collect::<Vec<_>>().join("\n"));
        }
        text.join("\n\n")
    }

    /// And in one line: "It cheats: gets goods for nothing · knows the whole map · Bonus: starts
    /// with more". Empty if there is nothing.
    pub(crate) fn cheat_line(&self, c: &Computer) -> String {
        let groups = self.cheat_groups(&c.cheats, c.head());
        let line = |(name, lines): &(String, Vec<String>)| format!("{name} {}", lines.join(", ")).trim_start().to_owned();
        groups.iter().map(line).collect::<Vec<_>>().join(" · ")
    }

    /// Only the words, for a list: "cheats" and "bonus", each empty if there is none.
    pub(crate) fn cheat_words(&self, cheats: impl Iterator<Item = Cheat> + Clone) -> [String; 2] {
        let word = |key: &str, there: bool| if there { self.t(key) } else { String::new() };
        [word("cheats", cheats.clone().any(Cheat::is_cheating)), word("bonus", cheats.clone().any(Cheat::is_bonus))]
    }

    pub(crate) fn minds(&self) -> Page {
        let (l, items) = (&self.at.minds, self.mind_items());
        let mut p = Page::new("minds", "minds", &self.t("minds"));
        let mut act = Vec::new();
        if self.world.minds.is_empty() {
            p = p.with("story", self.empty("minds-none", "minds-none-text"));
            act.push(self.main("new", "mind-new", Some(Sign::Plus)));
        } else {
            p = p.with("search", self.search("search", &l.text, "search"));
            match self.seen_row(&items, l).and_then(|n| self.mind_named(&n)) {
                Some(m) => {
                    let story = Body::Story { title: m.name.as_str().into(), text: self.mind_text(m).into(), pic: None };
                    let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
                    p = p.with("list", Body::Items(items.clone())).with("story", story).first(first);
                }
                None => p = p.with("story", self.empty("no-hits", "no-hits-text")),
            }
            if let Some(m) = self.chosen_row(&items, l).and_then(|n| self.mind_named(&n)) {
                let titled = |i: Item| Item { note: m.name.as_str().into(), ..i };
                if m.own {
                    act.push(titled(self.main("edit", "mind-edit", Some(Sign::Gear))));
                    act.push(self.small("copy", "mind-copy", None));
                } else {
                    // somebody else's stays as it is
                    act.push(titled(self.main("copy", "mind-copy", Some(Sign::Plus))));
                }
                act.push(self.small("share", "copy-text", None));
                act.push(self.small("delete", "delete", Some(Sign::Cross)));
            }
        }
        p = p.with("act", Body::Items(Items::new("mind-act", act)));
        let mut more = Vec::new();
        if !self.world.minds.is_empty() {
            more.push(self.small("new", "mind-new", Some(Sign::Plus)));
        }
        more.push(self.small("paste", "paste-text", None));
        p.with("more", self.small_items("mind-more", more)).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    pub(crate) fn on_minds(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Text(t), "search") => self.at.minds.text = t.clone(),
            (What::Press, "new") => self.out(Out::NewMind),
            (What::Press, "paste") => self.out(Out::Paste),
            (What::Press, _) => {
                let items = self.mind_items();
                let row = name.starts_with("mind:");
                if row && !self.choose_row("minds", &items, name) {
                    return;
                }
                let Some(m) = self.chosen_row(&items, &self.at.minds).and_then(|n| self.mind_named(&n)).cloned() else { return };
                match if row { "edit" } else { name } {
                    "edit" if m.own => self.out(Out::EditMind(m.id)),
                    "edit" | "copy" => self.out(Out::CopyMind(m.id)),
                    "share" => {
                        let text = wusel_share::encode(wusel_share::Kind::Ai, &self.world.version, &m.recipe);
                        self.copy(ui, text);
                    }
                    "delete" => self.ask_delete(ui, &m.name, Then::Do(vec![Out::DeleteMind(m.id)])),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// What was in a pasted text (`Out::ReadMind`): shown before it is taken.
    pub fn mind_read(&mut self, ui: &mut Ui, mind: Result<Mind, String>) {
        match mind {
            Err(why) => self.error(ui, &why),
            Ok(m) => {
                // the question shows its text as it is
                let text = self.mind_text(&m).replace(['*', '\\'], "");
                let q = Question { title: m.name.clone(), text, ..self.question("", "", &["cancel", "paste-take"]) };
                let row = format!("mind:{}", m.id);
                self.over(ui, None, Place::Center, Over::Ask(q, Then::TakeMind(Box::new(m), row)));
            }
        }
    }
}
