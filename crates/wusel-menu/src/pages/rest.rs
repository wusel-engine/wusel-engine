// SPDX-License-Identifier: GPL-3.0-or-later

//! Smaller pages: achievements, credits, news, the first start, loading, and
//! the question after a match (its page: `statistics`).

use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
    thanks,
    words::plain,
    world::*,
};
use wusel_match::GameId;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

/// The page of the program.
const OURS: &str = "https://github.com/wusel-engine/wusel-engine";
/// Where players and makers talk with each other.
pub const DISCORD: &str = "https://discord.gg/fzqeXfgyVQ";

/// Whose interface somebody wants, and the built-in preset for it: as it was in the old game, the
/// game's own menu with all that is better now, or one for all games.
pub(super) const MANNERS: [(&str, &str); 3] = [("manner-old", "vanilla"), (OWN_MENU, "recommended"), ("manner-new", "recommended")];
/// The one of these that needs a game whose menu one can have.
pub(super) const OWN_MENU: &str = "manner-game";

impl Menu {
    pub(crate) fn honours(&self) -> Page {
        let l = &self.at.honours;
        let items = self.kept("honour-list", l, || {
            let make = |h: &Honour| Item {
                note: h.text.as_str().into(),
                pic: self.pic(Picture::Honour(h.id.clone())),
                sign: h.done.then_some(Sign::Check),
                progress: h.progress.filter(|_| !h.done),
                ..Item::new(self.id(&format!("honour:{}", h.id)), &h.name)
            };
            self.world.honours.iter().map(make).collect()
        });
        let done = self.world.honours.iter().filter(|h| h.done).count().to_string();
        let p = Page::new("honours", "honours", &self.t("honours"));
        if items.items.is_empty() {
            return p.with("story", self.empty("honours-none", "honours-none-text"));
        }
        let all = items.items.len().to_string();
        let seen = self.seen_row(&items, l).and_then(|n| self.world.honours.iter().find(|h| n.strip_prefix("honour:") == Some(&h.id)));
        let mut p = p.note(&self.tw("honours-done", &[("done", &done), ("all", &all)])).with("list", Body::Items(items));
        if let Some(h) = seen {
            let state = match h.progress {
                _ if h.done => self.t("honour-done"),
                Some(part) => format!("{:.0} %", part * 100.0),
                None => self.t("honour-open"),
            };
            let text = format!("{}\n\n{}", plain(&h.text), plain(&state));
            p = p.with("story", Body::Story { title: h.name.as_str().into(), text: text.into(), pic: self.pic(Picture::Honour(h.id.clone())) });
        }
        p
    }

    /// This release and its rules.
    fn this_release(&self) -> Option<Credit> {
        let w = &self.world;
        if w.version.is_empty() {
            return None;
        }
        let game = |g: GameId| self.t(&format!("game-{}", tag(g)));
        let numbers = w.rules.iter().map(|(g, n)| self.tw("rules-of", &[("game", &game(*g)), ("number", n)]));
        let text = [self.tw("version", &[("version", &w.version)])].into_iter().chain(numbers).collect::<Vec<_>>().join("\n");
        let text = if w.rules.is_empty() { text } else { format!("{text}\n\n{}", self.t("rules-same")) };
        Some(Credit { name: "Wusel Engine".into(), text, page: Some(OURS.into()) })
    }

    /// The projects this engine stands on, what the client adds, and the
    /// authors of everything that was loaded from the community.
    fn thanks(&self) -> Vec<(String, Credit)> {
        let ours = thanks::ALL.iter().map(|(name, key, page)| Credit { name: (*name).into(), text: self.t(key), page: Some((*page).into()) });
        let ours = self.this_release().into_iter().chain(ours).chain(self.world.credits.iter().cloned()).enumerate().map(|(n, c)| (format!("credit:{n}"), c));
        let maps = self.world.library.iter().filter(|o| matches!(o.state, OfferState::Here { own, .. } if !own || o.kind == OfferKind::Data)).map(|o| {
            let by = if o.authors.is_empty() { self.t("author-unknown") } else { o.authors.join(", ") };
            let licence = o.licence.as_ref().map_or_else(|| self.t("licence-none"), |l| self.tw("licence", &[("name", l)]));
            let source = o.source.as_ref().map(|s| self.tw("source-code", &[("page", s)]));
            let lines = [o.title.clone(), self.tw("from-site", &[("site", &o.site)]), licence].into_iter().chain(source);
            (format!("credit:{}", o.id), Credit { name: by, text: lines.collect::<Vec<_>>().join("\n"), page: Some(o.page.clone()) })
        });
        ours.chain(maps).collect()
    }

    pub(crate) fn credits(&self) -> Page {
        let (l, all) = (&self.at.credits, self.thanks());
        let items = self.kept("credit-list", l, || {
            let make = |(id, c): &(String, Credit)| Item {
                sign: c.page.is_some().then_some(Sign::Globe),
                ..Item::new(self.id(id), &c.name)
            };
            all.iter().map(make).collect()
        });
        let of = |row: Option<std::rc::Rc<str>>| all.iter().find(|c| Some(c.0.as_str()) == row.as_deref()).map(|c| &c.1);
        let name = if self.world.only.is_some() { "original-credits" } else { "credits" };
        let mut p = Page::new("credits", "credits", &self.t(name)).note(&self.t("credits-text")).with("list", Body::Items(items.clone()));
        if let Some(c) = of(self.seen_row(&items, l)) {
            let page = c.page.as_ref().map_or(String::new(), |p| format!("\n\n{}", plain(p)));
            let text = format!("{}{page}", plain(&c.text));
            p = p.with("story", Body::Story { title: c.name.as_str().into(), text: text.into(), pic: None });
        }
        if of(self.chosen_row(&items, l)).is_some_and(|c| c.page.is_some()) {
            p = p.with("act", Body::Items(Items::new("credit-act", vec![self.main("page", "open-page", Some(Sign::Globe))])));
        }
        p
    }

    /// The way to where players talk with each other. It stands behind everything else, and only where
    /// there is room.
    pub(crate) fn discord(&self) -> Item {
        self.small("discord", "discord", Some(Sign::Talk))
    }

    pub(crate) fn news(&self) -> Page {
        let w = &self.world;
        let ready = matches!(w.update, Update::Ready(_));
        let state = match &w.update {
            Update::Ready(v) => self.tw("news-update", &[("version", v)]),
            Update::Closed(v) | Update::There(v) | Update::Full(v, _) => self.tw("news-there", &[("version", v)]),
            Update::Loading(_, part) => self.tw("news-loading", &[("part", &format!("{:.0}", part * 100.0))]),
            Update::None => self.tw("news-now", &[("version", &w.version)]),
        };
        let closed = matches!(w.update, Update::Closed(_));
        let act = match () {
            _ if ready => vec![self.main("restart", "restart", Some(Sign::Check)), self.small("later", "later", None)],
            _ if matches!(w.update, Update::There(_)) => vec![self.main("load", "update-load", Some(Sign::Down)), self.small("later", "later", None)],
            _ if closed => vec![self.main("page", "news-page", Some(Sign::Globe)), self.small("later", "later", None)],
            _ => vec![self.main("ok", if w.is_unread() { "news-read" } else { "ok" }, Some(Sign::Check))],
        };
        let act_later = act.len() > 1;
        // (beside a new version there is something else to decide)
        let act = if act_later { act } else { act.into_iter().chain([self.discord()]).collect() };
        // all versions, and above them everything since the last time if that is more than one
        let new = w.news.iter().filter(|n| n.new).count();
        let new_ones = new.to_string();
        let l = &self.at.news;
        let items = self.kept("news-list", l, || {
            let several = Item::new(self.id("news:new"), &self.tw("news-several", &[("n", &new_ones)]));
            // (a word, not a sign: nobody has to guess what a star means, and the days stay below each other)
            let mark = |n: &News| match &w.update {
                _ if n.version == w.version => Some("news-here"),
                Update::Ready(v) if n.version == *v => Some("news-ready"),
                _ => n.new.then_some("news-fresh"),
            };
            let one = |n: &News| {
                let name = mark(n).map_or(n.version.clone(), |m| format!("{} · {}", n.version, self.t(m)));
                Item { note: n.date.as_str().into(), ..Item::new(self.id(&format!("news:{}", n.version)), &name) }
            };
            // (who has only just come reads what the program is, not what has changed; later that stands at the end)
            let about = || Item::new(self.id("news:about"), &self.t("news-about"));
            let (before, after) = if self.at.newcomer { (Some(about()), None) } else { ((new > 1).then_some(several), Some(about())) };
            before.into_iter().chain(w.news.iter().map(one)).chain(after).collect()
        });
        // (once is enough: the list says which one this is)
        let listed = items.items.len() > 1 && matches!(w.update, Update::None) && w.news.iter().any(|n| n.version == w.version);
        let mut p = Page::new("news", "news", &self.t("news")).note(if listed { "" } else { &state });
        let seen = self.seen_row(&items, l);
        let seen = seen.as_deref().and_then(|n| n.strip_prefix("news:"));
        let (title, text) = match (seen, seen.and_then(|v| w.news.iter().find(|n| n.version == v))) {
            (_, Some(n)) => (self.tw("news-version", &[("version", &n.version)]), self.brought(&[n])),
            (Some("about"), None) => (self.t("news-about"), self.what_it_is()),
            (Some(_), None) => (self.tw("news-since", &[("n", &new_ones)]), self.brought(&w.news.iter().filter(|n| n.new).collect::<Vec<_>>())),
            (None, None) => (state, String::new()),
        };
        // (why it does not come by itself)
        let text = match &w.update {
            Update::Closed(_) => format!("{}\n\n{text}", self.t("news-closed")),
            Update::Full(_, missing) => format!("{}\n\n{text}", self.tw("news-full", &[("size", &self.megabytes(*missing))])),
            _ => text,
        };
        if items.items.len() > 1 {
            p = p.with("list", Body::Items(items));
        }
        p.with("story", Body::Story { title: title.into(), text: text.into(), pic: None })
            .with("act", Body::Items(Items::new("news-act", act)))
            .first(if act_later { "later" } else { "ok" })
    }

    /// What the program is and can do, for somebody who has only just come.
    fn what_it_is(&self) -> String {
        let point = |key: &str| format!("• {}", plain(&self.tw(&format!("news-about-{key}"), &[("report", &self.t("report"))])));
        ["games", "play", "rules", "hands", "more", "help", "report"].map(point).join("\n")
    }

    /// What these versions brought, by game.
    fn brought(&self, news: &[&News]) -> String {
        crate::telling::told(news, self.world.only, |g| self.t(&g.map_or("name".into(), |g| format!("game-{}", tag(g)))))
    }

    pub(crate) fn news_seen(&mut self) {
        self.world.news.iter_mut().for_each(|n| n.new = false);
        (self.at.news.chosen, self.at.news.seen) = Default::default();
        if matches!(self.world.update, Update::Full(..)) {
            self.world.update_came = false;
        }
        self.out(Out::NewsSeen);
    }

    /// The same by itself, once after an update and before anything else on the start page. Whoever
    /// closes it without reading finds it at the button of the version.
    pub fn tell_unread(&mut self, ui: &mut Ui) {
        let w = &self.world;
        if !w.news_opens || self.page() != "start" || !self.sheets.is_empty() || w.first || w.report.crashed || w.together() {
            return;
        }
        if self.tell_news(ui) {
            self.world.news_opens = false;
            self.out(Out::NewsTold);
        }
    }

    /// What is new since the last time in a small window over the page, with one button: read. All
    /// versions are on a page of their own, which has a place elsewhere. `false`: there is nothing
    /// new, or a version waits for a restart.
    pub(crate) fn tell_news(&mut self, ui: &mut Ui) -> bool {
        let new: Vec<&News> = self.world.news.iter().filter(|n| n.new).collect();
        let (Some(newest), Update::None) = (new.first(), &self.world.update) else { return false };
        let title = match new.len() {
            1 => self.tw("news-new", &[("version", &newest.version)]),
            n => self.tw("news-since", &[("n", &n.to_string())]),
        };
        let q = Question { id: crate::menu::TOLD.into(), title, text: self.brought(&new), ..self.question("", "", &["news-read"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Read));
        true
    }

    pub(crate) fn welcome(&self) -> Page {
        let of = |k: &String| self.world.options.iter().find(|o| o.key == *k);
        let entries: Vec<Entry> = self.world.welcome.iter().filter_map(of).map(|o| self.option_entry(o, self.option_value(o))).collect();
        let (mut title, mut text) = (self.t("welcome-title"), self.t("welcome-text"));
        let mut p = Page::new("welcome", "welcome", &self.t("welcome"));
        // all answers can be seen at once, and for whom they are; what the chosen one means stands in the text
        let manner = self.manner();
        if let Some(at) = manner {
            let help = |m: &str| self.t(&format!("{m}-desc"));
            let item = |m: &&str| Item { help: help(*m).into(), note: self.t(&format!("{m}-note")).into(), first: *m == MANNERS[at].0, ..Item::new(self.id(*m), &self.t(*m)) };
            // (here is no game yet whose menu one could have)
            let both = [MANNERS[0].0, MANNERS[2].0];
            let items = Items { chosen: both.iter().position(|m| *m == MANNERS[at].0), ..Items::new("manners", both.iter().map(item).collect()) };
            p = p.with("main", Body::Items(items));
            // the question is the heading beside its answers
            title = self.t("manner");
            text = format!("{}: {}\n\n{text}", self.t(MANNERS[at].0), help(MANNERS[at].0));
        }
        p = p.with("story", Body::Story { title: title.into(), text: plain(&text).into(), pic: None });
        if !entries.is_empty() {
            p = p.with(if manner.is_some() { "rules" } else { "main" }, Body::Options(entries.into()));
        }
        p.with("act", Body::Items(Items::new("welcome-act", vec![self.main("ok", "welcome-ok", Some(Sign::Check))]))).with("help", Body::Explain(3)).first("ok")
    }

    /// Which of `MANNERS` is chosen; `None`: somebody else decides, or there is an own preset already.
    pub(super) fn manner(&self) -> Option<usize> {
        let now = self.world.presets.get(self.world.preset).filter(|p| p.built_in && self.world.preset_fixed.is_none())?;
        let all = MANNERS.iter().all(|m| self.world.presets.iter().any(|p| p.id == m.1));
        all.then(|| self.at.manner.unwrap_or(if now.base > 0 { 2 } else { 0 }))
    }

    /// The first start is over: play like that, campaigns too.
    pub(super) fn use_manner(&mut self) {
        let Some(at) = self.manner().filter(|_| self.at.manner.is_some()) else { return };
        let Some(n) = self.world.presets.iter().position(|p| p.id == MANNERS[at].1) else { return };
        let base = self.world.presets[n].base;
        // (of the menu Vanilla has its own opinion, but here no game has one)
        let menu = self.world.options.iter().find(|o| o.key == "menu" && self.world.originals.is_empty()).map(|o| self.option_value(o));
        self.use_preset(n);
        self.world.campaign_preset = base;
        self.out(Out::CampaignPreset(base));
        if at == 0 {
            // few entries are easier for a beginner. (The option is not among the others yet: it says
            // nothing before there is a menu of one game.)
            let few = ("menus_tidy", 1);
            for (key, value) in menu.map(|v| ("menu", v)).into_iter().chain([few]) {
                self.world.options.iter_mut().filter(|o| o.key == key).for_each(|o| o.value = value);
                self.out(Out::Set { key: key.into(), value });
            }
        }
    }

    pub(crate) fn loading(&self) -> Page {
        let l = &self.world.loading;
        let pic = l.picture.clone().and_then(|p| self.pic(p));
        let bar = Item { progress: Some(l.part.unwrap_or(0.0).clamp(0.0, 1.0)), rank: Rank::Small, ..Item::new(self.id("bar"), &l.title) };
        let mut p = Page::new("loading", "loading", &self.t("loading"))
            .with("story", Body::Story { title: l.title.as_str().into(), text: plain(&l.tip).into(), pic })
            .with("bar", self.small_items("loading-bar", vec![bar]));
        if l.can_stop {
            let stop = if l.begins { "leave-match" } else { "stop-loading" };
            p = p.with("act", Body::Items(Items::new("loading-act", vec![self.main("stop", stop, Some(Sign::Cross))])));
        }
        p
    }

    /// Nobody waits any longer, and nobody leaves a match with others by mistake.
    pub(crate) fn stop_loading(&mut self, ui: &mut Ui) {
        if !self.world.loading.begins {
            return self.out(Out::StopLoading);
        }
        let q = self.question("ask-leave", "ask-leave-begun", &["no", "ask-leave-yes"]);
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::StopLoading])));
    }

    /// Over a match that has ended for the people here: nobody is sent away from it.
    pub fn ask_after_match(&mut self, ui: &mut Ui) {
        let (Some(e), Some(r), "start") = (&self.world.ended, &self.world.result, self.page()) else { return };
        let (title, text, stay) = match r.won {
            Some(true) => ("victory", "won-text", "play-on"),
            _ => ("defeat", "lost-text", "look-on"),
        };
        let away = if e.mission { "to-campaign" } else { "to-start" };
        let mut ways = vec![stay, "statistics", away];
        if self.world.to_replay {
            ways.insert(2, "to-replay");
        }
        let mut q = self.question(title, text, &ways);
        let time = self.played(r);
        let lines = [r.text.as_str(), &time, &e.numbers, &q.text];
        q.text = lines.into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Ended));
    }

    /// Over a match that somebody is about to leave. `note`: since when nothing of it is kept.
    /// `save`: it can still be saved; else they only say whether they mean it.
    pub fn ask_leaving(&mut self, ui: &mut Ui, note: &str, save: bool) {
        let ways: &[&str] = if save { &["play-on", "leave-match", "save-and-leave"] } else { &["play-on", "leave-match"] };
        let q = Question { text: note.into(), ..self.question("ask-leave-match", "", ways) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Away));
    }

    pub(crate) fn on_rest(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let kind = self.page();
        if let Some(key) = name.strip_prefix("opt:") {
            return self.turn_option(ui, key, &e.what);
        }
        if kind == "result" && self.on_statistics(e, name) {
            return;
        }
        if e.what != What::Press {
            return;
        }
        match (kind, name) {
            ("credits", _) => {
                if name.starts_with("credit:") && self.at.credits.chosen != name {
                    self.at.credits.chosen = name.into();
                    return;
                }
                let all = self.thanks();
                let c = all.iter().find(|c| c.0 == self.at.credits.chosen).or(all.first());
                if let Some(page) = c.and_then(|c| c.1.page.clone()) {
                    self.out(Out::Web(page));
                }
            }
            ("honours", _) => self.at.honours.chosen = name.into(),
            ("news", _) if name.starts_with("news:") => self.at.news.chosen = name.into(),
            ("news", "restart" | "load") => self.take_update(ui),
            ("update", "play") => self.play_old(),
            ("news", "page") => self.out(Out::Web(format!("{OURS}/releases/latest"))),
            ("news", "ok") => {
                self.news_seen();
                self.back(ui);
            }
            ("news", "later") => self.back(ui),
            ("welcome", n) if MANNERS.iter().any(|m| m.0 == n) => self.at.manner = MANNERS.iter().position(|m| m.0 == n),
            ("welcome", "ok") => {
                // (without a game: whoever has one is asked which, too)
                self.use_manner();
                self.world.first = false;
                self.at.newcomer = true;
                self.out(Out::Welcomed);
                self.open(ui, "start");
            }
            ("loading", "stop") => self.stop_loading(ui),
            ("result", "next") => self.out(Out::Next),
            ("result", "again") => self.out(Out::Again),
            ("result", "watch") => {
                if let Some(id) = self.world.result.as_ref().and_then(|r| r.replay.clone()) {
                    self.out(Out::WatchReplay(id));
                }
            }
            ("result", "start") => self.open(ui, "start"),
            ("result", "away") => self.out(Out::Ended { leave: true }),
            _ => {}
        }
    }
}
