// SPDX-License-Identifier: GPL-3.0-or-later

//! Smaller pages: achievements, credits, news, the first start, loading, and
//! what comes after a match.

use crate::{
    menu::{Menu, Over, Question, Then, color},
    out::Out,
    thanks,
    words::plain,
    world::*,
};
use wusel_input::action::Action;
use wusel_match::GameId;
use std::rc::Rc;
use wusel_ui::{
    node::{self, Align, Chart, Column, Curve, Id, Len, Sign, column, disc, grid, label, note, press, row, scroll},
    page::*,
    theme::Plate,
    ui::{Event, Grip, Place, Ui, What},
};

/// The step for a scale up to `high` with about `parts` parts: 1, 2 or 5 with zeros.
fn round_step(high: u32, parts: u32) -> u32 {
    let rough = high.div_ceil(parts).max(1);
    let ten = 10u32.pow(rough.ilog10());
    [1, 2, 5].into_iter().map(|n| n * ten).find(|s| *s >= rough).unwrap_or(ten * 10)
}

/// The page of the program.
const OURS: &str = "https://github.com/wusel-engine/wusel-engine";
/// Where players and makers talk with each other.
pub const DISCORD: &str = "https://discord.gg/fzqeXfgyVQ";

/// Whose interface somebody wants, and the built-in preset for it: as it was in the old game, the
/// game's own menu with all that is better now, or one for all games.
pub(super) const MANNERS: [(&str, &str); 3] = [("manner-old", "vanilla"), (OWN_MENU, "recommended"), ("manner-new", "recommended")];
/// The one of these that needs a game whose menu one can have.
pub(super) const OWN_MENU: &str = "manner-game";

/// More curves than this at once are a tangle.
const CURVES: usize = 12;

/// Seconds from the left of the curves to their right.
fn length(c: &Course) -> u32 {
    c.lines.iter().flat_map(|l| &l.points).map(|p| p.0).max().unwrap_or(0).max(60)
}

/// The number at a time, in a straight line between two points.
fn value_at(points: &[(u32, u32)], time: u32) -> f32 {
    match (points.iter().position(|p| p.0 >= time), points.last()) {
        (Some(0), _) => points[0].1 as f32,
        (Some(n), _) => {
            let (a, b) = (points[n - 1], points[n]);
            let part = (time - a.0) as f32 / (b.0 - a.0).max(1) as f32;
            a.1 as f32 + (b.1 as f32 - a.1 as f32) * part
        }
        (None, last) => last.map_or(0.0, |p| p.1 as f32),
    }
}

/// Everybody's share of the whole, one above the other. Those that are not shown are one grey
/// area above all.
fn stacked(c: &Course, shown: &[u8], long: u32) -> Vec<Curve> {
    let times: Vec<u32> = c.lines.first().map_or_else(Vec::new, |l| l.points.iter().map(|p| p.0).collect());
    let of = |l: &Line, n: usize| l.points.get(n).map_or(0, |p| u64::from(p.1));
    let whole: Vec<u64> = (0..times.len()).map(|n| c.lines.iter().map(|l| of(l, n)).sum()).collect();
    let mut below = vec![0u64; times.len()];
    let mut curves = Vec::new();
    let mut add = |lines: Vec<&Line>, color, text: String| {
        for (n, b) in below.iter_mut().enumerate() {
            *b += lines.iter().map(|l| of(l, n)).sum::<u64>();
        }
        let point = |n: usize| (times[n] as f32 / long as f32, below[n] as f32 / whole[n].max(1) as f32);
        curves.push(Curve { color, text: text.into(), points: (0..times.len()).map(point).collect() });
    };
    let (own, others): (Vec<&Line>, Vec<&Line>) = c.lines.iter().partition(|l| shown.contains(&l.who.0));
    own.into_iter().for_each(|l| add(vec![l], color(l.who.2), l.who.0.to_string()));
    if !others.is_empty() {
        add(others, OTHERS, "…".into());
    }
    curves
}

/// Of everybody together who has no colour in a picture.
const OTHERS: [u8; 4] = [128, 128, 128, 255];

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
            _ => vec![self.main("ok", "ok", Some(Sign::Check))],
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
            p = p.with("act", Body::Items(Items::new("loading-act", vec![self.main("stop", "stop-loading", Some(Sign::Cross))])));
        }
        p
    }

    /// How long the match was, and whether somebody cheated in it.
    fn played(&self, r: &Outcome) -> String {
        let cheated = if r.cheated { self.t("cheated") } else { String::new() };
        let all = [self.tw("played", &[("time", &clock(r.seconds))]), cheated];
        all.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ")
    }

    pub(crate) fn result(&self) -> Page {
        let Some(r) = &self.world.result else {
            let act = vec![self.main("start", "to-start", None)];
            return Page::new("result", "result", &self.t("result")).with("act", Body::Items(Items::new("result-act", act)));
        };
        let title = self.t(match r.won {
            Some(true) => "victory",
            Some(false) => "defeat",
            None => "result",
        });
        let mut p = Page::new("result", "result", &title);
        let time = self.played(r);
        if r.text.is_empty() && !(r.tables.is_empty() && r.courses.is_empty()) {
            // room for the numbers
            p = p.note(&[r.title.as_str(), &time].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · "));
        } else {
            p = p.with("story", Body::Story { title: r.title.as_str().into(), text: plain(format!("{time}\n\n{}", r.text).trim()).into(), pic: None });
        }
        let all = r.tables.len() + r.courses.len();
        let at = self.at.table.min(all.saturating_sub(1));
        if let Some(t) = r.tables.get(at) {
            let column = |t: &str, w: Len, least: f32, align: f32, drop: u8| Column { title: t.into(), w, least, align, drop };
            let mut columns = vec![column("", Len::Units(56.0), 56.0, 0.5, 0), column(&self.t("col-who"), Len::Fill(2.0), 170.0, 0.0, 0)];
            // the last ones are left out first where there is no room
            columns.extend(t.columns.iter().enumerate().map(|(n, c)| column(c, Len::Fill(1.0), 84.0, 1.0, n.min(200) as u8)));
            let row = |(number, name, colour, values): &(u8, String, u8, Vec<String>)| {
                let mut cells = vec![Cell::Place { number: *number as usize, color: color(*colour) }, Cell::Name(name.as_str().into())];
                let value = |n: usize| values.get(n).map_or(Cell::Empty, |v| Cell::Number(v.as_str().into()));
                cells.extend((0..t.columns.len()).map(value));
                Person { id: self.id(&format!("score:{number}")), seat: None, who: Who::Here, cells }
            };
            p = p.with("people", Body::People(People { id: self.id("scores"), columns, rows: t.rows.iter().map(row).collect() }));
        }
        if let Some(c) = self.course() {
            p = p.with("people", self.curves(c));
        }
        if all > 1 {
            let names = r.tables.iter().map(|t| &t.name).chain(r.courses.iter().map(|c| &c.name)).cloned().collect();
            p = p.with("tabs", Body::Pick(Pick { tabs: true, ..self.pick("table", "", names, at) }));
        }
        let mut act = Vec::new();
        let mut add = |on: bool, name: &str, key: &str, sign: Option<Sign>| {
            if on {
                act.push(if act.is_empty() { self.main(name, key, sign) } else { self.small(name, key, sign) });
            }
        };
        add(r.next, "next", "next-mission", Some(Sign::Right));
        add(r.again, "again", "again", None);
        add(true, "start", "to-start", None);
        add(r.replay.is_some(), "watch", "watch-replay", None);
        if let Some(e) = &self.world.ended {
            // (over the match itself; the next mission is behind it)
            act = vec![self.main("away", if e.mission { "to-campaign" } else { "to-start" }, None)];
        }
        let first = act.first().map_or(Id::NONE, |i| i.id);
        p.with("act", Body::Items(Items::new("result-act", act))).first(first).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// The curves on the page now, if it shows any.
    fn course(&self) -> Option<&Course> {
        let r = self.world.result.as_ref()?;
        let at = self.at.table.min((r.tables.len() + r.courses.len()).saturating_sub(1));
        r.courses.get(at.checked_sub(r.tables.len())?)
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

    /// The curves that are shown: everybody's, or of a crowd the leading ones and those that
    /// somebody picked.
    fn curves_shown(&self, c: &Course) -> Vec<u8> {
        let mut all: Vec<(u32, u8)> = c.lines.iter().map(|l| (l.points.last().map_or(0, |p| p.1), l.who.0)).collect();
        if all.len() > CURVES {
            if let Some(picked) = &self.at.curves {
                return picked.clone();
            }
            all.sort_by_key(|(high, n)| (std::cmp::Reverse(*high), *n));
            all.truncate(CURVES);
        }
        all.into_iter().map(|a| a.1).collect()
    }

    /// The curves, and below who is who and how much they have at the time somebody points at.
    fn curves(&self, c: &Course) -> Body {
        let shown = self.curves_shown(c);
        let many = c.lines.len() > CURVES;
        let long = length(c);
        let shown_lines = || c.lines.iter().filter(|l| shown.contains(&l.who.0));
        let high = if c.shares { 100 } else { c.lines.iter().flat_map(|l| &l.points).map(|p| p.1).max().unwrap_or(0).max(4) };
        // even numbers with room above the highest curve
        let step = if c.shares { 25 } else { round_step(high, 4) };
        let top = high.div_ceil(step) * step;
        const TIMES: [u32; 10] = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600];
        let time = TIMES.into_iter().find(|t| long / 60 / t <= 6).unwrap_or(long / 360);
        let when = |minutes: u32| match time < 30 {
            true => self.tw("axis-minutes", &[("n", &minutes.to_string())]),
            false => self.tw("axis-hours", &[("n", &format!("{}:{:02}", minutes / 60, minutes % 60))]),
        };
        let unit = |n: u32| if c.shares { format!("{n} %") } else { n.to_string() };
        let place = |p: &(u32, u32)| (p.0 as f32 / long as f32, p.1 as f32 / top as f32);
        let curves = if c.shares {
            stacked(c, &shown, long)
        } else {
            shown_lines().rev().map(|l| Curve { color: color(l.who.2), text: l.who.0.to_string().into(), points: l.points.iter().map(place).collect() }).collect()
        };
        let moment = self.at.moment.map(|t| t.min(long));
        let chart = Chart {
            curves,
            up: (0..=top / step).map(|n| ((n * step) as f32 / top as f32, unit(n * step).into())).collect(),
            along: (0..=long / 60 / time).map(|n| ((n * time * 60) as f32 / long as f32, when(n * time).into())).collect(),
            filled: c.shares,
            mark: moment.map(|t| t as f32 / long as f32),
            pointed: true,
        };
        let at = moment.unwrap_or(long);
        let all: f32 = c.lines.iter().map(|l| value_at(&l.points, at)).sum();
        let value = |l: &Line| match (value_at(&l.points, at), c.shares) {
            (v, false) => format!("{v:.0}"),
            (v, true) => format!("{:.0} %", 100.0 * v / all.max(1.0)),
        };
        let who: Vec<(Id, (u8, String, u8), String)> = c.lines.iter().map(|l| (self.id(&format!("curve:{}", l.who.0)), l.who.clone(), value(l))).collect();
        let help = self.t("curves-help");
        let time = self.tw("curves-at", &[("time", &clock(at.into()))]);
        let id = self.id("chart");
        Body::Own(Rc::new(move |_| {
            let one = |(id, (number, name, colour), value): &(Id, (u8, String, u8), String)| {
                let words = row(vec![note(name).lines(1), label(value).lines(1)]).gap(8.0).align(Align::Center, Align::Start);
                let node = row(vec![disc(color(*colour), usize::from(*number)).width(Len::Units(30.0)).height(Len::Units(30.0)), words]).gap(8.0).align(Align::Center, Align::Start);
                if many { press(*id, node.pad(6.0, 4.0)).plate(Plate::Tab).chosen(shown.contains(number)).help(&help) } else { node }
            };
            let names = grid(190.0, 6, who.iter().map(one).collect()).gap(if many { 4.0 } else { 10.0 }).wide();
            let names = if many { scroll(node::id("curve-names"), names).height(Len::Units(150.0)) } else { names };
            column(vec![node::chart(chart.clone()).id(id).fill(), note(&time).lines(1), names]).gap(12.0).fill()
        }))
    }

    pub(crate) fn on_rest(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let kind = self.page();
        if let Some(key) = name.strip_prefix("opt:") {
            return self.turn_option(ui, key, &e.what);
        }
        if let (What::Press, Some(n)) = (&e.what, name.strip_prefix("curve:").and_then(|n| n.parse::<u8>().ok())) {
            if let Some(mut shown) = self.course().map(|c| self.curves_shown(c)) {
                if shown.contains(&n) { shown.retain(|x| *x != n) } else { shown.push(n) }
                self.at.curves = Some(shown);
            }
            return;
        }
        if let (What::Point { at, grip }, "chart") = (&e.what, name) {
            if *grip != Grip::Cancel {
                self.at.moment = self.course().map(|c| (at.0.clamp(0.0, 1.0) * length(c) as f32) as u32);
            }
            return;
        }
        if let (What::Choose(n), "table") = (&e.what, name) {
            self.at.table = *n;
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
            ("news", "ok" | "later") => {
                self.news_seen();
                self.back(ui);
            }
            ("welcome", n) if MANNERS.iter().any(|m| m.0 == n) => self.at.manner = MANNERS.iter().position(|m| m.0 == n),
            ("welcome", "ok") => {
                // (without a game: whoever has one is asked which, too)
                self.use_manner();
                self.world.first = false;
                self.at.newcomer = true;
                self.out(Out::Welcomed);
                self.open(ui, "start");
            }
            ("loading", "stop") => self.out(Out::StopLoading),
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

#[cfg(test)]
mod tests {
    use super::round_step;

    #[test]
    fn scales_are_even() {
        for (high, step) in [(1, 1), (4, 1), (7, 2), (17, 5), (24, 10), (31, 10), (160, 50), (4999, 2000), (90_000, 50_000)] {
            assert_eq!(round_step(high, 4), step, "{high}");
        }
    }
}
