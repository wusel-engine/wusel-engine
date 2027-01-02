// SPDX-License-Identifier: GPL-3.0-or-later

//! The games somebody has, and what the program makes of them: one line for each, with what belongs to it below it. Whoever
//! plays says once that they have bought them, for all at the same time; then a copy of each is made in our own folder, and
//! for Settlers IV the finer pictures are loaded if that is wanted. The lines and the button show how far this is, and nobody
//! has to wait for it: the next page comes while it goes on. This is what somebody sees first on a computer, and once more
//! with games found later or copied by an earlier version. Whoever puts it off plays from the folder of the game and is asked
//! again the next time.

use super::games::shops_of;
use crate::{
    menu::{Menu, Over, Question, Then},
    out::{Out, OwnStep},
    thanks::SHOPS,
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

/// The kind of the page.
pub const KIND: &str = "bought";
/// The 10th Anniversary of Settlers II, as [`SHOPS`] and the sources call it, and the finer pictures of Settlers IV.
const TENTH: &str = "s2-10th";
const HD: &str = "hd";
/// What those take once they are unpacked.
const FINER_TAKES: u64 = 5_000_000_000;
/// The games with a line, in this order.
const ROWS: [&str; 4] = ["s1", "s2", "s3", "s4"];

#[derive(Default)]
pub struct Bought {
    /// "I have bought these games."
    sure: bool,
    /// Games whose copies were begun here.
    begun: Vec<String>,
    /// What was said about the finer pictures of Settlers IV.
    finer: Option<bool>,
    /// The folder with changed files that was told of here.
    told: Option<String>,
}

impl Menu {
    pub(crate) fn asks_bought(&self) -> bool {
        // (in the menu of a game that somebody has said it of nobody is asked about the others; and nobody is asked before all
        // that was said is forgotten)
        let w = &self.world;
        let about = w.only.or(w.home).map_or(!w.to_confirm.is_empty(), |g| w.to_confirm.contains(&g));
        about && !w.put_off && w.over.is_none() && !w.starts_over
    }

    /// So many gigabytes, as people say it.
    pub(super) fn in_gigabytes(&self, bytes: u64) -> String {
        self.tw("bought-size", &[("size", &self.decimal(&format!("{:.1}", bytes as f64 / 1e9)))])
    }

    /// Games that were said yes to, whose copy neither is there nor comes: somebody has stopped it, or it went wrong.
    fn stopped(&self) -> Vec<GameId> {
        let (w, got) = (&self.world, &self.world.getting);
        let comes = |t: &str| got.done.iter().chain(&got.waits).any(|x| x == t) || w.own_copies.iter().flat_map(|c| &c.now).any(|n| n.0 == t);
        // (one with changed files says so itself)
        let odd = |t: &str| w.odd.as_ref().is_some_and(|o| o.tag == t);
        let all = [GameId::S1, GameId::S2, GameId::S3, GameId::S4].into_iter().filter(|g| w.own_copies.is_some() && w.installed(tag(*g)));
        all.filter(|g| !comes(tag(*g)) && !odd(tag(*g)) && !w.to_confirm.contains(g)).collect()
    }

    /// Our copies of these are made, or what is missing of them.
    fn copy_these(&mut self, games: Vec<GameId>) {
        let tags: Vec<String> = games.iter().map(|g| tag(*g).to_string()).collect();
        let new = |all: &[String]| tags.iter().filter(|t| !all.contains(t)).cloned().collect::<Vec<_>>();
        let (begun, waits) = (new(&self.at.bought.begun), new(&self.world.getting.waits));
        self.at.bought.begun.extend(begun);
        self.world.getting.waits.extend(waits);
        self.out(Out::Confirmed(games));
    }

    /// How it is with a game and our copy of it.
    pub(crate) fn copy_line(&self, t: &str) -> Item {
        let (g, got, copies) = (self.game_files(t), &self.world.getting, self.world.own_copies.as_ref());
        let now = copies.filter(|c| !c.waits).and_then(|c| c.now.as_ref()).filter(|n| n.0 == t).map(|n| n.1);
        let has = |all: &[String]| all.iter().any(|x| x == t);
        let odd = self.world.odd.as_ref().is_some_and(|o| o.tag == t && !o.copy && !(o.changed.is_empty() && o.missing.is_empty()));
        let mut help = g.incomplete.clone().unwrap_or_default();
        let (state, sign) = if let Some(why) = &g.problem {
            help = why.clone();
            (self.t(if g.broken { "files-broken" } else { "files-problem" }), Some(Sign::Cross))
        } else if g.folder.is_none() {
            (self.t("bought-missing"), Some(Sign::Lock))
        } else if let Some(part) = now {
            (self.tw("bought-runs", &[("part", &percent(part))]), None)
        } else if has(&got.done) {
            (self.t(if has(&self.at.bought.begun) { "bought-done" } else { "bought-there" }), Some(Sign::Check))
        } else if odd {
            help = self.t("bought-fresh");
            (self.t("bought-odd"), Some(Sign::Cross))
        } else if has(&got.waits) {
            (self.t("bought-waits"), None)
        } else if self.stopped().iter().any(|g| tag(*g) == t) {
            (self.t("bought-failed"), Some(Sign::Cross))
        } else {
            (if g.edition.is_empty() { self.t("bought-there") } else { g.edition.to_string() }, Some(Sign::Check))
        };
        Item { badge: badge(t).into(), help: help.into(), ..self.state_line(&format!("line:{t}"), &self.t(&format!("game-{t}")), &state, sign) }
    }

    /// How to get a game that is not here: say where it lies, or buy it.
    pub(crate) fn ways_to(&self, t: &str) -> Vec<Item> {
        let of = if t == TENTH { TENTH } else { badge(t) };
        let place = Item { badge: of.into(), help: self.t("bought-where").into(), ..Item::new(self.id(&format!("where:{t}")), &self.t("files-choose")) };
        let shop = |(n, shop): (usize, &str)| Item {
            badge: of.into(),
            note: self.t("bought-shops").into(),
            help: self.t("bought-shops-help").into(),
            rank: Rank::Small,
            ..Item::new(self.id(&format!("shop:{n}")), shop)
        };
        [Item { rank: Rank::Small, ..place }].into_iter().chain(shops_of(t).map(shop)).collect()
    }

    /// One of the buttons from [`Menu::ways_to`]. False: it was none of them.
    pub(crate) fn way_taken(&mut self, ui: &mut Ui, name: &str) -> bool {
        if let Some(t) = name.strip_prefix("where:") {
            match t {
                // (not one of the games that are played: it lies among the other things that somebody can add)
                TENTH => self.show_source(ui, TENTH),
                // (nothing of it can be seen before the system allows that: there is the button for it)
                _ if self.world.no_access => {
                    self.open(ui, "files");
                    self.at.files = format!("folder:{t}");
                    self.refresh(ui);
                }
                _ if self.world.can.folders => self.out(Out::ChooseFolder(t.into())),
                _ => self.type_folder(ui, t),
            }
        } else if let Some(s) = name.strip_prefix("shop:").and_then(|n| SHOPS.get(n.parse::<usize>().ok()?)) {
            self.out(Out::Web(s.2.into()));
        } else {
            return false;
        }
        true
    }

    /// The line about the finer pictures of Settlers IV, and what can be done about them.
    fn finer_line(&self) -> Option<(Item, Option<Item>)> {
        let f = self.world.getting.finer.as_ref()?;
        let asked = self.at.bought.finer;
        let load = |key: &str| Item { badge: HD.into(), rank: Rank::Small, ..Item::new(self.id("finer-load"), &self.t(key)) };
        let (state, sign, way, help) = match f {
            Fetch::Away if asked == Some(false) => (self.t("bought-finer-later"), None, Some(load("settle-load")), ""),
            Fetch::Away => (self.in_gigabytes(self.world.getting.finer_bytes), None, None, ""),
            Fetch::Coming(part) => (self.tw("bought-loads", &[("part", &percent(*part))]), None, None, ""),
            Fetch::Here => (self.t(if asked == Some(true) { "bought-done" } else { "bought-there" }), Some(Sign::Check), None, ""),
            Fetch::Failed(why) => (self.t("bought-finer-failed"), Some(Sign::Cross), Some(load("setup-once-more")), &**why),
        };
        let help = if help.is_empty() { self.t("bought-finer-help") } else { help.into() };
        Some((Item { badge: HD.into(), rank: Rank::Small, help: help.into(), ..self.state_line("line:hd", &self.t("settle-finer"), &state, sign) }, way))
    }

    /// All lines, and the buttons in them.
    fn bought_rows(&self) -> (Vec<Item>, Vec<Item>) {
        let (mut rows, mut ways) = (Vec::new(), Vec::new());
        for t in ROWS.into_iter().filter(|t| self.world.offers(t)) {
            let line = self.copy_line(t);
            if matches!(line.sign, Some(Sign::Lock)) || line.sign == Some(Sign::Cross) && &*line.note != self.t("bought-failed").as_str() {
                ways.extend(self.ways_to(t));
            }
            rows.push(line);
            if t == "s2" {
                let here = self.world.getting.tenth;
                let state = self.t(if here { "bought-there" } else { "bought-missing" });
                let name = self.t("bought-solid");
                let line = self.state_line("line:s2-10th", &name, &state, here.then_some(Sign::Check));
                rows.push(Item { badge: TENTH.into(), rank: Rank::Small, help: self.t("bought-solid-help").into(), ..line });
                ways.extend((!here).then(|| self.ways_to(TENTH)).into_iter().flatten());
            }
            if t == "s4" && self.world.installed(t) && let Some((line, way)) = self.finer_line() {
                rows.push(line);
                ways.extend(way);
            }
        }
        (rows, ways)
    }

    /// How much of all that was begun is done, 0 to 1.
    pub(crate) fn whole_part(&self) -> f32 {
        let (got, at) = (&self.world.getting, &self.at.bought);
        let now = self.world.own_copies.as_ref().and_then(|c| c.now.as_ref());
        let games: std::collections::BTreeSet<&String> = at.begun.iter().filter(|t| got.done.contains(t)).chain(&got.waits).collect();
        let of = |t: &String| match now {
            _ if got.done.contains(t) => 1.0,
            Some((n, part)) if n == t => *part,
            _ => 0.0,
        };
        let finer = match got.finer {
            Some(Fetch::Coming(part)) => Some(part),
            Some(Fetch::Here) if at.finer == Some(true) => Some(1.0),
            _ => None,
        };
        let all: Vec<f32> = games.into_iter().map(of).chain(finer).collect();
        all.iter().sum::<f32>() / all.len().max(1) as f32
    }

    /// What stands on the button while this goes on.
    pub(crate) fn whole_says(&self) -> String {
        let finer = self.world.getting.finer.as_ref().is_some_and(|f| matches!(f, Fetch::Coming(_)) || *f == Fetch::Here && self.at.bought.finer == Some(true));
        self.tw(if finer { "bought-bar-finer" } else { "bought-bar" }, &[("part", &percent(self.whole_part()))])
    }

    /// What the copies take that were not said yes to, and what is free: only if it does not fit.
    fn no_room(&self) -> Option<(u64, u64)> {
        let c = self.world.own_copies.as_ref()?;
        let asked = |r: &&OwnCopy| !r.done && self.world.to_confirm.iter().any(|g| tag(*g) == r.tag || *g == GameId::S4 && r.tag == HD);
        let needs = c.rows.iter().filter(asked).map(OwnCopy::left).sum();
        let free = c.free?;
        (free < needs).then_some((needs, free))
    }

    pub(crate) fn bought(&self) -> Page {
        let w = &self.world;
        let nothing = !ROWS.iter().any(|t| w.installed(t));
        let asks = !nothing && !w.to_confirm.is_empty();
        let (rows, ways) = self.bought_rows();
        let (copies, no_room) = (w.own_copies.as_ref(), self.no_room().filter(|_| asks));
        let mut says = Vec::new();
        let bad = |s: &str| format!("*{}*", plain(s));
        if copies.is_some_and(|c| c.waits) {
            says.push(bad(&self.t("own-waits")));
        }
        if let Some(why) = copies.and_then(|c| c.failed.as_ref()) {
            says.push(bad(why));
        }
        if let Some((needs, free)) = no_room {
            says.push(bad(&self.tw("bought-full", &[("needs", &self.in_gigabytes(needs)), ("free", &self.in_gigabytes(free))])));
        }
        // (the one word that is new here stands out)
        let word = format!("*{}*", plain(&self.t("bought-cache")));
        let text = plain(&self.tw("bought-text", &[("cache", "\u{1}")])).replace('\u{1}', &word);
        match nothing {
            true => says.extend([plain(&self.t("bought-none")), text]),
            false => says.extend([text, plain(&self.t("bought-text-free")), plain(&self.t("bought-text-some"))]),
        }
        let act = match () {
            _ if nothing => vec![self.small("bought-more", "files-others", None), self.main("bought-ok", "files-again", Some(Sign::Search))],
            _ if asks => {
                let sure = self.at.bought.sure;
                let help = if sure { String::new() } else { self.t("bought-not-sure") };
                let ok = Item { locked: !sure || no_room.is_some(), help: help.into(), ..self.main("bought-ok", "bought-make", None) };
                vec![Item { help: self.t("bought-later").into(), ..self.small("bought-later", "later", None) }, ok]
            }
            _ if w.getting.is_busy() => {
                let bar = Item { progress: Some(self.whole_part()), locked: true, name: self.whole_says().into(), ..self.main("bought-ok", "settle-ok", None) };
                vec![self.small("bought-on", "bought-on", None), bar]
            }
            _ if !self.stopped().is_empty() => vec![self.small("bought-again", "own-go-on", None), self.main("bought-ok", "settle-ok", None)],
            _ => vec![self.main("bought-ok", "settle-ok", None)],
        };
        let mut p = Page::new(KIND, KIND, &self.t("bought"))
            .note(&if w.first { self.step(2) } else { String::new() })
            .with("rows", Body::Items(Items::new("bought-rows", rows)))
            .with("ways", Body::Items(Items::new("bought-ways", ways)))
            .with("story", Body::Story { title: "".into(), text: says.join("\n\n").into(), pic: None });
        if asks {
            let sure = Entry::new(self.id("bought-all"), &self.t("bought-all"), &self.t("bought-help"), Value::Switch(self.at.bought.sure));
            p = p.with("sure", Body::Options(vec![sure].into()));
        }
        let first = if asks && !self.at.bought.sure { "bought-all" } else if w.getting.is_busy() && !asks && !nothing { "bought-on" } else { "bought-ok" };
        p.with("act", Body::Items(Items::new("bought-act", act))).first(self.id(first)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    pub(crate) fn on_bought(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Switch(on), "bought-all") => {
                self.at.bought.sure = *on;
                self.refresh(ui);
            }
            (What::Press, "bought-ok") if !ROWS.iter().any(|t| self.world.installed(t)) => self.out(Out::Rescan),
            (What::Press, "bought-ok") if !self.world.to_confirm.is_empty() => {
                if !std::mem::take(&mut self.at.bought.sure) || self.no_room().is_some() {
                    return self.refresh(ui);
                }
                // (said of these, and not of those that are found later)
                let games = std::mem::take(&mut self.world.to_confirm);
                self.copy_these(games);
                if self.world.installed("s4") && self.world.getting.finer == Some(Fetch::Away) && self.at.bought.finer.is_none() {
                    self.ask_finer(ui, None);
                }
                self.refresh(ui);
            }
            (What::Press, "bought-ok") if self.world.getting.is_busy() => {}
            (What::Press, "bought-ok" | "bought-on" | "bought-later") => self.put_off(ui),
            (What::Press, "bought-again") => {
                self.copy_these(self.stopped());
                self.refresh(ui);
            }
            (What::Press, "bought-more") => self.open(ui, "files"),
            (What::Press, "finer-load") => self.finer_answered(ui, true),
            (What::Press, _) => _ = self.way_taken(ui, name),
            _ => {}
        }
    }

    /// On to what comes next; nobody is asked twice while the program runs.
    pub(crate) fn put_off(&mut self, ui: &mut Ui) {
        // (the client keeps that, for the menu after a match is another one)
        if !std::mem::replace(&mut self.world.put_off, true) {
            self.out(Out::PutOff);
        }
        match self.world.first {
            true if self.world.have().is_empty() => self.open(ui, "files"),
            true => self.first_step(ui),
            false => self.open(ui, self.opening()),
        }
    }

    /// Changed files are told of here only once for a folder: the line says it, too.
    pub(crate) fn tells_odd_here(&mut self, folder: &str) -> bool {
        self.page() == KIND && self.at.bought.told.replace(folder.into()).as_deref() != Some(folder)
    }

    // ---- the finer pictures of Settlers IV ----

    /// The one thing that is asked about: gigabytes, and the game can be played without them. `step`: how fine they shall be
    /// then, for whoever has chosen that in the settings.
    pub(crate) fn ask_finer(&mut self, ui: &mut Ui, step: Option<usize>) {
        let size = self.in_gigabytes(self.world.getting.finer_bytes);
        let mut lines = vec![self.t("settle-finer-long"), self.t("settle-finer-who"), self.tw("settle-finer-size", &[("size", &size)])];
        // (together with the copies that are still to come)
        let c = self.world.own_copies.as_ref();
        let needs = self.world.getting.finer_bytes + FINER_TAKES + c.map_or(0, |c| c.rows.iter().filter(|r| !r.done && self.world.getting.waits.contains(&r.tag)).map(OwnCopy::left).sum());
        if let Some(free) = c.and_then(|c| c.free).filter(|f| *f < needs) {
            lines.push(self.tw("bought-full", &[("needs", &self.in_gigabytes(needs)), ("free", &self.in_gigabytes(free))]));
        }
        let text = lines.join("\n\n");
        let mut q = Question { text, ..self.question("settle-finer-ask", "", &["settle-finer-no", "settle-finer-yes"]) };
        q.answers.insert(1, "settlers4-hd.com".into());
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Finer(step)));
    }

    /// Also to whether it is tried once more.
    pub(crate) fn finer_answered(&mut self, ui: &mut Ui, yes: bool) {
        let stops = matches!(self.world.getting.finer, Some(Fetch::Failed(_) | Fetch::Coming(_)));
        self.at.bought.finer = Some(yes);
        if yes || stops {
            self.world.getting.finer = Some(if yes { Fetch::Coming(0.0) } else { Fetch::Away });
            self.out(Out::Fetch { finer: true, on: yes });
        }
        self.refresh(ui);
    }

    /// Whether somebody has said yes or no to them since the program began.
    pub(crate) fn finer_was_asked(&self) -> bool {
        self.at.bought.finer.is_some()
    }

    /// How far the program is with the copies and the finer pictures.
    pub fn getting(&mut self, ui: &mut Ui, now: Getting) {
        if self.world.getting == now {
            return;
        }
        let failed = |g: &Getting| if let Some(Fetch::Failed(why)) = &g.finer { Some(why.clone()) } else { None };
        let fails = failed(&now).filter(|_| failed(&self.world.getting).is_none());
        self.world.getting = now;
        let page = self.page();
        self.ask_finer_once(ui);
        if let Some(why) = fails.filter(|_| self.sheets.is_empty() && [KIND, "games", super::which_ground::KIND, "options", "topic"].contains(&page)) {
            let text = [why, self.t("finer-failed-play")].join("\n\n");
            let q = Question { text, ..self.question("finer-failed", "", &["settle-finer-no", "setup-once-more"]) };
            self.over(ui, None, Place::Center, Over::Ask(q, Then::FinerAgain));
        }
        if [KIND, "anew", "missing", super::which_ground::KIND, "options", "topic"].contains(&page) {
            self.refresh(ui);
        }
    }

    /// The games were looked for again, or one was shown.
    pub(crate) fn look_at_copies(&mut self) {
        if self.page() == KIND {
            self.out(Out::Own(OwnStep::Look));
        }
    }
}

pub(super) fn percent(part: f32) -> String {
    format!("{:.0}", part.clamp(0.0, 1.0) * 100.0)
}
