// SPDX-License-Identifier: GPL-3.0-or-later

//! Savegames and replays: two lists that work alike.

use super::List;
use crate::{
    menu::{Menu, Over, Question, Then},
    out::{Errand, Out},
    words::plain,
    world::*,
};
use wusel_input::action::Action;
use wusel_match::GameId;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

fn of_game(games: &[GameId], t: &str) -> bool {
    t.is_empty() || games.iter().any(|g| tag(*g) == t)
}

impl Menu {
    fn save_items(&self) -> Items {
        let l = &self.at.saves;
        self.kept("save-list", l, || {
            let shown = |s: &&Save| of_game(&s.games, self.game_of(l)) && Menu::fits(&l.text, &[&s.name, &s.map, &s.when]);
            let make = |s: &Save| {
                let sign = if s.elsewhere { Some(Sign::Globe) } else if s.network { Some(Sign::Person) } else { None };
                let map = if s.map == s.name { "" } else { s.map.as_str() };
                let cheated = if s.cheated { self.t("cheated") } else { String::new() };
                let item = Item {
                    badge: self.badges_of(&s.games).into(),
                    note: Menu::line(&[map, &s.when, &cheated]).into(),
                    pic: s.picture.clone().and_then(|p| self.pic(p)),
                    sign,
                    ..Item::new(self.id(&format!("save:{}", s.id)), &s.name)
                };
                match &s.broken {
                    Some(why) => Menu::lock(Item { help: why.as_str().into(), ..item }),
                    None => item,
                }
            };
            self.world.saves.iter().filter(shown).map(make).collect()
        })
    }

    fn replay_items(&self) -> Items {
        let l = &self.at.replays;
        self.kept("replay-list", l, || {
            let shown = |r: &&Replay| {
                let mut words = vec![r.name.as_str(), &r.map, &r.when];
                words.extend(r.players.iter().map(String::as_str));
                of_game(&r.games, self.game_of(l)) && Menu::fits(&l.text, &words)
            };
            let make = |r: &Replay| {
                let map = if r.map == r.name { "" } else { r.map.as_str() };
                let cheated = if r.cheated { self.t("cheated") } else { String::new() };
                let item = Item {
                    badge: self.badges_of(&r.games).into(),
                    note: Menu::line(&[&self.needs_note(r.needs.as_ref()), map, &r.when, &cheated]).into(),
                    pic: r.picture.clone().and_then(|p| self.pic(p)),
                    sign: r.kept.then_some(Sign::Star),
                    ..Item::new(self.id(&format!("replay:{}", r.id)), &r.name)
                };
                self.needy(item, r.needs.as_ref(), true)
            };
            self.world.replays.iter().filter(shown).map(make).collect()
        })
    }

    pub(crate) fn save_named(&self, name: &str) -> Option<&Save> {
        let id = name.strip_prefix("save:")?;
        self.world.saves.iter().find(|s| s.id == id)
    }

    fn replay_named(&self, name: &str) -> Option<&Replay> {
        let id = name.strip_prefix("replay:")?;
        self.world.replays.iter().find(|r| r.id == id)
    }

    /// What both pages have in common: all but story and buttons.
    fn list_page(&self, kind: &str, l: &List, items: &Items, there: impl Fn(&str) -> bool, all: usize) -> Page {
        let (game, tags) = self.game_tabs(&l.game, there);
        let mut p = Page::new(kind, kind, &self.t(kind));
        if all == 0 {
            return p.with("story", self.empty(&format!("{kind}-none"), &format!("{kind}-none-text")));
        }
        if tags.len() > 2 {
            p = p.with("game", Body::Pick(game));
        }
        p = p.with("search", self.search("search", &l.text, "search"));
        if items.items.is_empty() {
            return p.with("story", self.empty("no-hits", "no-hits-text")).first("search");
        }
        let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
        p.with("list", Body::Items(items.clone())).first(first).hint(Action::Confirm, &self.t("hint-choose")).hint(Action::Search, &self.t("search"))
    }

    fn games_line(&self, games: &[GameId]) -> String {
        games.iter().map(|g| self.t(&format!("game-{}", tag(*g)))).collect::<Vec<_>>().join(", ")
    }

    pub(crate) fn saves(&self) -> Page {
        let (l, items) = (&self.at.saves, self.save_items());
        let mut p = self.list_page("saves", l, &items, |t| self.world.saves.iter().any(|s| of_game(&s.games, t)), self.world.saves.len());
        if let Some(s) = self.seen_row(&items, l).and_then(|n| self.save_named(&n)) {
            // (those of Settlers IV made by 0.5.0 and older do not say how long)
            let time = if s.seconds > 0 { self.tw("played", &[("time", &clock(s.seconds))]) } else { String::new() };
            let rules = s.rules.as_ref().and_then(|c| self.rules_name(c)).map_or(String::new(), |n| format!("{}: {n}", self.t("rules-word")));
            let mut lines = vec![s.map.clone(), self.games_line(&s.games), s.when.clone(), time, rules];
            for (on, key) in [(s.auto, "save-auto"), (s.network, "save-network"), (s.elsewhere, "save-elsewhere"), (s.cheated, "cheated")] {
                if on {
                    lines.push(self.t(key));
                }
            }
            lines.retain(|l| !l.is_empty());
            let broken = s.broken.as_ref().map_or(String::new(), |b| format!("*{}*\n\n", plain(b)));
            let pic = s.picture.clone().and_then(|p| self.pic(p));
            let text = format!("{broken}{}", plain(&lines.join("\n")));
            p = p.with("story", Body::Story { title: s.name.as_str().into(), text: text.into(), pic });
        }
        if let Some(s) = self.chosen_row(&items, l).and_then(|n| self.save_named(&n)) {
            let titled = |i: Item| Item { note: s.name.as_str().into(), ..i };
            let mut act = Vec::new();
            if s.elsewhere {
                act.push(titled(self.main("download", "save-fetch", Some(Sign::Down))));
            } else {
                let load = titled(self.main("load", "load", Some(Sign::Flag)));
                act.push(match &s.broken {
                    Some(why) => Item { locked: true, help: why.as_str().into(), ..load },
                    None => load,
                });
                if s.network && s.broken.is_none() {
                    act.push(self.small("host", "save-host", Some(Sign::Person)));
                }
                act.push(self.small("rename", "rename", None));
            }
            act.push(self.small("delete", "delete", Some(Sign::Cross)));
            p = p.with("act", Body::Items(Items::new("save-act", act)));
        }
        // (the start page of one game has no other way to them)
        if self.world.only.is_some() && self.tidy() {
            p = p.with("more", self.small_items("saves-more", vec![self.small("replays", "replays", Some(Sign::Play))]));
        }
        p
    }

    pub(crate) fn replays(&self) -> Page {
        let (l, items) = (&self.at.replays, self.replay_items());
        let there = |t: &str| self.world.replays.iter().any(|r| of_game(&r.games, t));
        let mut p = self.list_page("replays", l, &items, there, self.world.replays.len());
        if let Some(r) = self.seen_row(&items, l).and_then(|n| self.replay_named(&n)) {
            let mut lines = vec![r.map.clone(), self.games_line(&r.games), r.when.clone(), self.tw("played", &[("time", &clock(r.seconds))])];
            if !r.players.is_empty() {
                lines.push(self.tw("played-by", &[("names", &r.players.join(", "))]));
            }
            if let Some((when, at)) = &r.parent {
                let key = if when.is_empty() { "replay-parent-lost" } else { "replay-parent" };
                lines.push(self.tw(key, &[("when", when), ("time", &clock(*at))]));
            }
            for (on, key) in [(r.network, "replay-network"), (r.kept, "replay-kept"), (r.still == Still::Left, "replay-left"), (r.cheated, "cheated")] {
                if on {
                    lines.push(self.t(key));
                }
            }
            lines.retain(|l| !l.is_empty());
            let pic = r.picture.clone().and_then(|p| self.pic(p));
            let needs = r.needs.as_ref().map_or(String::new(), |n| format!("*{}*\n\n", plain(&self.needs_words(n, true))));
            let text = format!("{needs}{}", plain(&lines.join("\n")));
            p = p.with("story", Body::Story { title: r.name.as_str().into(), text: text.into(), pic });
        }
        if let Some(r) = self.chosen_row(&items, l).and_then(|n| self.replay_named(&n)) {
            let mut act = vec![match &r.needs {
                Some(n) => self.release_button("watch", n, "watch"),
                None => {
                    let watch = Item { note: r.name.as_str().into(), ..self.main("watch", "watch-replay", Some(Sign::Right)) };
                    let help = if r.still == Still::Here { self.t("replay-here") } else { String::new() };
                    Item { locked: r.still == Still::Here, help: help.into(), ..watch }
                }
            }];
            if r.needs.is_none() && r.still != Still::Here && self.door_names().len() > 1 {
                act.push(self.small("together", "watch-together", Some(Sign::Person)));
            }
            act.extend([
                self.small("keep", if r.kept { "replay-let-go" } else { "replay-keep" }, Some(Sign::Star)),
                self.small("rename", "rename", None),
                self.small("delete", "delete", Some(Sign::Cross)),
            ]);
            p = p.with("act", Body::Items(Items::new("replay-act", act)));
        }
        p
    }

    pub(crate) fn on_saves(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let kind = self.page();
        let saves = kind == "saves";
        match (&e.what, name) {
            (What::Choose(n), "game") => {
                let w = &self.world;
                let there = |t: &str| if saves { w.saves.iter().any(|s| of_game(&s.games, t)) } else { w.replays.iter().any(|r| of_game(&r.games, t)) };
                let (_, tags) = self.game_tabs("", there);
                let tag = tags.get(*n).copied().unwrap_or("").to_string();
                if let Some(l) = self.at.list(kind) {
                    l.game = tag;
                }
            }
            (What::Press, "replays") if saves => self.open(ui, "replays"),
            (What::Text(t), "search") => {
                if let Some(l) = self.at.list(kind) {
                    l.text = t.clone();
                }
            }
            (What::Press, "together") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose("show-door".into(), e.seat)),
            (What::Press, _) => {
                let items = if saves { self.save_items() } else { self.replay_items() };
                let mut what = name;
                if self.at.is_row(name) {
                    if !self.choose_row(kind, &items, name) {
                        return;
                    }
                    what = "";
                }
                if saves { self.with_save(ui, &items, what) } else { self.with_replay(ui, &items, what) }
            }
            _ => {}
        }
    }

    fn with_save(&mut self, ui: &mut Ui, items: &Items, what: &str) {
        let Some(s) = self.chosen_row(items, &self.at.saves).and_then(|n| self.save_named(&n)).cloned() else { return };
        match what {
            "" | "load" if !s.elsewhere => match s.broken {
                Some(why) => self.error(ui, &why),
                None => self.out_alone(ui, Out::Load(s.id)),
            },
            "" | "download" if s.elsewhere => self.out(Out::FetchSave(s.id)),
            "host" => self.out_alone(ui, Out::HostSave(s.id)),
            "rename" => self.rename(ui, "save", &s.id, &s.name),
            "delete" => self.ask_delete(ui, &s.name, Then::Do(vec![Out::DeleteSave(s.id)])),
            _ => {}
        }
    }

    fn with_replay(&mut self, ui: &mut Ui, items: &Items, what: &str) {
        let Some(r) = self.chosen_row(items, &self.at.replays).and_then(|n| self.replay_named(&n)).cloned() else { return };
        match what {
            "" | "watch" => match &r.needs {
                Some(n) => self.to_release(ui, n, Errand::Replay(r.id)),
                None => self.out_alone(ui, Out::WatchReplay(r.id)),
            },
            "keep" => {
                if let Some(x) = self.world.replays.iter_mut().find(|x| x.id == r.id) {
                    x.kept = !r.kept;
                }
                self.out(Out::KeepReplay { id: r.id, keep: !r.kept });
            }
            "rename" => self.rename(ui, "replay", &r.id, &r.name),
            "delete" => self.ask_delete(ui, &r.name, Then::Do(vec![Out::DeleteReplay(r.id)])),
            _ => {}
        }
    }

    /// Who may come to watch a replay together.
    pub(crate) fn show_doors(&self) -> Items {
        let all = self.door_names().into_iter().filter(|d| d.0 != Door::Here).enumerate();
        let items = all.map(|(n, d)| Item { rank: Rank::Small, ..Item::new(self.id(&format!("choice:{n}")), &d.1) }).collect();
        Items::new("choice", items)
    }

    pub(crate) fn show_door_chosen(&mut self, ui: &mut Ui, choice: usize) {
        let items = self.replay_items();
        let Some(id) = self.chosen_row(&items, &self.at.replays).and_then(|n| self.replay_named(&n)).map(|r| r.id.clone()) else { return };
        let Some((door, _)) = self.door_names().into_iter().filter(|d| d.0 != Door::Here).nth(choice) else { return };
        self.out_alone(ui, Out::ShowReplay { id, door });
    }

    /// Ask for another name.
    pub(crate) fn rename(&mut self, ui: &mut Ui, kind: &'static str, id: &str, now: &str) {
        let most = match kind {
            "preset" => 32,
            "start" => super::my_starts::NAME,
            _ => 60,
        };
        let q = Question { input: Some((now.into(), self.t("new-name"), most)), ..self.question("rename", "", &["cancel", "rename"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Rename(kind, id.into())));
    }

    pub(crate) fn ask_delete(&mut self, ui: &mut Ui, name: &str, then: Then) {
        let q = Question { text: self.tw("ask-delete", &[("name", name)]), ..self.question("delete", "", &["no", "delete"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, then));
    }
}
