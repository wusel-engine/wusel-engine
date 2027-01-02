// SPDX-License-Identifier: GPL-3.0-or-later

//! Which of the original games somebody wants to play, and the start page for
//! it: few entries, the same for all games.

use super::{named, shelf::is_strict};
use crate::{
    menu::Menu,
    out::Out,
    thanks::SHOPS,
    words::plain,
    world::*,
};
use std::rc::Rc;
use wusel_catalog::campaigns::Kind;
use wusel_input::action::Action;
use wusel_match::GameId;
use wusel_ui::{
    node::{Id, Sign},
    page::*,
    ui::{Event, Ui, What},
};

/// The entries of a game's main menu: what they open, and the word on them.
type Entries = &'static [(&'static str, &'static str)];

/// Few entries, the same for all games: who plays now and then finds what they look for at once, and everything else is on the
/// page it belongs to. Each has its place, which stays empty in a game without it, so that nothing moves from one game to
/// another. The last match stands beside them where there is room.
const PLACES: Entries = &[
    ("tutorial", "lessons"),
    ("single", "original-alone"),
    ("online", "original-multi"),
    ("saves", "load-short"),
    ("continue", "continue"),
];

/// Their signs. (A house: one learns to build. The flag is that of the report below them.)
const SIGNS: [(&str, Sign); 5] = [
    ("tutorial", Sign::House),
    ("single", Sign::Person),
    ("online", Sign::Globe),
    ("continue", Sign::Play),
    ("saves", Sign::Save),
];

/// The games beside each other where one chooses. (Widelands is none of them: a match of Settlers II can
/// have its economy, and its own menu opens where its files are.)
const BESIDE: [GameId; 4] = [GameId::S1, GameId::S2, GameId::S3, GameId::S4];

/// Where a game is sold: the number of each shop among [`SHOPS`], and its name.
pub(super) fn shops_of(t: &str) -> impl Iterator<Item = (usize, &'static str)> {
    SHOPS.iter().enumerate().filter(move |(_, s)| s.0 == t).map(|(n, s)| (n, s.1))
}

/// What is behind "Single player".
const ALONE: Entries = &[("campaigns", "campaigns"), ("maps", "original-maps"), ("generator", "generator")];

/// The first menu is chosen and waits for its look.
pub struct Dressing {
    /// Its game is the only one: nobody was asked.
    by_itself: bool,
    told: bool,
}

impl Menu {
    /// The first questions are asked here: this page is one of them.
    fn asks(&self) -> bool {
        self.world.first && self.world.questions() == "games"
    }

    /// The game to begin with: the one whose menu it is or was, or the first that is here.
    fn at_home(&self) -> Option<GameId> {
        let here = |g: &GameId| self.world.originals.contains(g) && self.world.installed(tag(*g)) && self.world.offers(tag(*g));
        self.world.only.into_iter().chain(self.world.home).chain(BESIDE).chain([GameId::Wl]).find(here)
    }

    /// What the program may do by itself.
    pub(crate) fn own_doings(&self) -> Vec<Entry> {
        let of = |k: &String| self.world.options.iter().find(|o| o.key == *k);
        self.world.welcome.iter().filter_map(of).map(|o| self.option_entry(o, self.option_value(o))).collect()
    }

    /// This page of the first start says so, or leads there.
    pub fn tells_own_doings(&self) -> bool {
        [self.world.questions(), "start"].contains(&self.page())
    }

    /// The way to that, if there is any of it.
    pub(super) fn to_own_doings(&self) -> Option<Item> {
        let all = self.own_doings();
        let names: Vec<&str> = all.iter().map(|e| &*e.name).collect();
        (!names.is_empty()).then(|| Item { help: names.join(" · ").into(), ..self.small("behind:rules", "by-itself", Some(Sign::Gear)) })
    }

    /// Below the games at the first start: only what the program may do by itself, one step further.
    fn first_questions(&self, p: Page) -> Page {
        match self.to_own_doings() {
            Some(_) => p.with("rules", Body::Options(self.own_doings().into())),
            None => p,
        }
    }

    /// The first start: with one game its own menu, else the question which one.
    pub fn first_step(&mut self, ui: &mut Ui) {
        let Some(g) = self.world.only_one() else { return self.open(ui, self.world.questions()) };
        if ["files", "bought"].contains(&self.page()) && self.waits_for_grounds(ui, g) {
            return;
        }
        self.move_in(g);
        self.dress(ui, true);
    }

    /// The first start is over with the choice of a game.
    fn first_step_with(&mut self, ui: &mut Ui, g: GameId) {
        self.move_in(g);
        self.dress(ui, false);
    }

    /// The first menu opens, but not over a page in another look that is still being changed for it.
    fn dress(&mut self, ui: &mut Ui, by_itself: bool) {
        if self.world.dresses && ["files", "games", "bought"].contains(&self.page()) {
            self.at.dressing = Some(Dressing { by_itself, told: false });
        } else {
            self.dressed(ui, by_itself);
        }
    }

    /// (With a game nobody was asked for the first start is not over before somebody has seen what the
    /// program does by itself, see `first_done`.)
    fn dressed(&mut self, ui: &mut Ui, by_itself: bool) {
        match by_itself {
            true => self.at.by_itself = true,
            false => self.first_done(),
        }
        self.open(ui, self.opening());
    }

    /// Whether another look is still to come, said by the client before each picture of the pages
    /// ([`World::dresses`]).
    pub fn look_comes(&mut self, ui: &mut Ui, comes: bool) {
        let Some(d) = &mut self.at.dressing else { return };
        if !comes {
            let by_itself = d.by_itself;
            return self.dressed(ui, by_itself);
        }
        if !std::mem::replace(&mut d.told, true) {
            ui.notify(&self.t("chains-coming"), 3.0);
        }
    }

    /// From now on the program does by itself what it may.
    pub(super) fn first_done(&mut self) {
        self.world.first = false;
        self.at.newcomer = true;
        self.out(Out::Welcomed);
    }

    /// The menu is that of this game.
    fn move_in(&mut self, g: GameId) {
        if self.world.home.replace(g) != Some(g) {
            self.out(Out::Original(g));
        }
        // (what somebody has made their own, or somebody else decides, stays)
        let free = self.world.preset_fixed.is_none() && self.world.presets.get(self.world.preset).is_some_and(|p| p.built_in);
        let own = free || self.world.only.is_some();
        self.world.only = own.then_some(g);
        if !own {
            // (all games are there: the lists begin with this one)
            (self.at.campaigns.game, self.at.maps.list.game) = (tag(g).into(), tag(g).into());
        }
        self.guests_changed();
    }

    pub(crate) fn games_page(&self) -> Page {
        let (asks, home) = (self.asks(), self.at_home());
        // (at the first start nothing is played yet)
        let last = self.world.only.or(self.world.home).filter(|_| !asks);
        let make = |g: &GameId| {
            let t = tag(*g);
            // (a copy that is damaged keeps its tile, which leads to what can be done about it)
            let there = self.world.installed(t) || self.game_files(t).broken;
            let item = Item {
                badge: badge(t).into(),
                first: home == Some(*g),
                ..Item::new(self.id(&format!("look:{t}")), &self.t(&format!("game-{t}")))
            };
            if !there {
                // (nothing to press itself: the ways to it are its buttons)
                return Menu::lock(Item { locked: true, note: self.t("bought-missing").into(), help: self.t("games-lacking").into(), ..item });
            }
            // (its name is made from the player's files; whatever has none there gets a sign of ours)
            let own = self.pic(Picture::Game(t.into()));
            let word = if is_on_trial(*g) { self.t("experimental") } else { String::new() };
            // (that it is being tried out stands on a ribbon across the picture of its name)
            let note = match () {
                _ if self.game_files(t).broken => self.t("files-broken"),
                _ if last == Some(*g) => self.t("games-last"),
                _ if own.is_some() => String::new(),
                _ => word.clone(),
            };
            let help = Menu::line(&[&item.name, &word]);
            Item { pic: own.or_else(|| self.pic(Picture::Sign(t.into(), true))), note: note.into(), help: help.into(), ..item }
        };
        let beside: Vec<GameId> = BESIDE.into_iter().filter(|g| self.world.originals.contains(g)).collect();
        let items: Vec<Item> = beside.iter().map(make).collect();
        let lacks = |g: &&GameId| !self.world.installed(tag(**g)) && !self.game_files(tag(**g)).broken;
        let shops: Vec<Item> = beside.iter().filter(lacks).flat_map(|g| self.ways_to(tag(*g))).collect();
        let chosen = last.and_then(|g| beside.iter().position(|x| *x == g));
        let mut p = Page::new("games", "games", &self.t("games")).with("main", Body::Items(Items { chosen, ..Items::new("game-list", items) }));
        if !shops.is_empty() {
            p = p.with("shops", self.small_items("game-shops", shops));
        }
        // (who wants everything as it was gets no picture of ours either)
        if !self.world.presets.get(self.world.preset).is_some_and(is_strict) {
            p = crate::choice::with_town(p);
        }
        let quit = self.world.can.quit.then(|| self.small("quit", "quit", Some(Sign::Cross)));
        let mut more: Vec<Item> = quit.into_iter().collect();
        if asks {
            p = self.first_questions(p);
            more.extend(self.to_own_doings());
        } else {
            more.push(self.small("options", "options", Some(Sign::Gear)));
            // the page of the platform
            if let Some((name, help)) = &self.world.extra {
                more.push(Item { help: help.as_str().into(), ..named(self.small("extra", "extra", Some(Sign::Globe)), name) });
            }
        }
        p = p.with("more", self.small_items("games-more", more));
        self.versioned(p).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// The option that lets the other games in, if there is another one here.
    pub(super) fn guests(&self) -> Option<&Opt> {
        self.world.options.iter().find(|o| o.key == "guests").filter(|_| self.world.have().len() > 1)
    }

    /// The guests come or go, or somebody is at home in another game now: what was arranged before
    /// may not be there any more.
    pub(crate) fn guests_changed(&mut self) {
        if !self.others() && !self.world.together() {
            self.world.setup = None;
            self.at.free.failed = None;
            self.forget_land();
        }
    }

    /// It comes into the menu or goes out of it. Whoever was at home there is asked for another game, or
    /// has the menu of all games.
    pub(crate) fn widelands_changed(&mut self) {
        let gone = |g: GameId| !self.world.offers(tag(g));
        let (home, only) = (self.world.home.is_some_and(gone), self.world.only.is_some_and(gone));
        if home {
            self.world.home = None;
        }
        if only {
            self.world.only = self.at_home();
            self.guests_changed();
        }
        // (what the lists and the lines of the presets say about their games)
        self.said += 1;
        self.lists.borrow_mut().clear();
    }

    pub(crate) fn on_games(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if let Some(key) = name.strip_prefix("opt:") {
            return self.turn_option(ui, key, &e.what);
        }
        if name == "extra" && e.what == What::Press {
            return self.out(Out::Extra);
        }
        match name {
            "quit" if e.what == What::Press => return self.ask_quit(ui),
            "which-version" if e.what == What::Press => return self.open(ui, "news"),
            _ => {}
        }
        if e.what == What::Press && self.way_taken(ui, name) {
            return;
        }
        if self.follow(ui, e, name) {
            return;
        }
        let Some(t) = name.strip_prefix("look:").filter(|_| e.what == What::Press) else { return };
        let Some(g) = self.world.originals.iter().copied().find(|g| tag(*g) == t) else { return };
        if self.game_files(t).broken {
            // (nobody plays with a copy that is not whole)
            return self.original_missing(ui, t);
        }
        if !self.world.installed(t) {
            // the way to its files, with this game chosen
            self.open(ui, "files");
            self.at.files = format!("folder:{t}");
            return self.refresh(ui);
        }
        self.choose_game(ui, g);
    }

    /// One that is here.
    pub(super) fn choose_game(&mut self, ui: &mut Ui, g: GameId) {
        if self.waits_for_grounds(ui, g) {
            return;
        }
        if self.asks() {
            return self.first_step_with(ui, g);
        }
        self.world.home = Some(g);
        if self.world.only != Some(g) {
            self.world.only = Some(g);
            self.guests_changed();
            // its lists begin where they begin, not at a row of the game before
            (self.at.campaigns, self.at.saves, self.at.replays, self.at.maps.list) = Default::default();
            self.at.shelf = None;
        }
        self.out(Out::Original(g));
        self.open(ui, self.opening());
    }

    /// The lessons of a game, if it has any.
    fn lessons(&self, g: GameId) -> Option<&wusel_catalog::Campaign> {
        self.world.campaigns.iter().find(|c| c.source == tag(g) && c.kind == Kind::Tutorial)
    }

    /// The menu is ours, and not the painted place of a look for all games ([`World::painted`]).
    pub(crate) fn is_drawn(&self) -> bool {
        self.world.only.is_some() || !self.world.painted
    }

    /// Whether a switch of the options is on; `None`: there is none.
    pub(crate) fn switched(&self, key: &str) -> Option<bool> {
        self.world.options.iter().find(|o| o.key == key).map(|o| o.value != 0)
    }

    /// "Campaigns": all of them.
    pub(crate) fn open_campaigns(&mut self, ui: &mut Ui) {
        self.at.lessons = false;
        self.open(ui, "campaigns");
    }

    /// The start page of the menu of one game.
    pub(crate) fn start_of(&self, g: GameId) -> Page {
        self.like_the_other(|single| self.start_of_as(g, single))
    }

    /// The first page or the one behind "Single player" (`make(true)`), each with the other one beside it ([`Page::alike`]).
    fn like_the_other(&self, make: impl Fn(bool) -> Page) -> Page {
        let single = self.at.single;
        let mut p = make(single);
        p.alike = Some(Alike { page: Rc::new(make(!single)), leads: single });
        p
    }

    fn start_of_as(&self, g: GameId, single: bool) -> Page {
        let (w, can) = (&self.world, &self.world.can);
        if single {
            return self.single(ALONE.iter().flat_map(|e| self.start_entry(g, *e)).collect(), w.people.len() < 2 && !w.together());
        }
        let of = |e: &(&str, &str)| match self.start_entry(g, *e) {
            all if all.is_empty() && e.0 == "tutorial" => {
                // (its lessons are still to be made)
                vec![Item { locked: true, rank: Rank::Normal, help: self.t("tutorial-later").into(), ..self.small("tutorial", "lessons", None) }]
            }
            all if all.is_empty() && e.0 != "continue" => vec![Item::new(Id::NONE, "")],
            all => all,
        };
        let mut main: Vec<Item> = PLACES.iter().flat_map(of).collect();
        for i in &mut main {
            i.sign = SIGNS.iter().find(|s| i.id == self.id(s.0)).map(|s| s.1);
        }
        let place = |name: &str| main.iter().position(|i| i.id == self.id(name));
        // whoever has played goes on; whoever has not begins with the lessons
        let (last, lessons) = (place("continue"), place("tutorial").filter(|n| !main[*n].locked));
        if let Some(i) = lessons.filter(|_| last.is_none()).and_then(|n| main.get_mut(n)) {
            i.note = self.t("tutorial-new").into();
        }
        if let Some((i, last)) = last.and_then(|n| main.get_mut(n)).zip(self.last()) {
            i.note = Menu::line(&[&last.title, &last.note]).into();
            // (for looks with room for it)
            i.pic = self.last_picture();
        }
        let begins = last.or_else(|| main.iter().position(|i| !i.id.is_none() && !i.locked));
        if let Some(i) = begins.and_then(|n| main.get_mut(n)) {
            i.first = true;
        }
        main.extend(self.test_match(Rank::Normal));
        // (little stands there: help is one step further, among the options; who plays is also beside those who play here
        // together, as it is the only way there; the number is that of the friends who are there)
        let name = w.people.first().map_or("", |p| p.name.trim());
        main.push(Item { badge: self.friends_here(), note: name.into(), ..self.small("people", "profile-friends", Some(Sign::Person)) });
        if can.editor {
            main.push(self.small("editor", "editor-short", Some(Sign::Brush)));
        }
        main.push(self.small("options", "options", Some(Sign::Gear)));
        if can.quit {
            main.push(Item { rank: Rank::Normal, ..self.small("quit", "quit", Some(Sign::Cross)) });
        }
        let mut p = Page::new("start", "start", &self.t(&format!("game-{}", tag(g)))).with("main", Body::Items(Items::new("start-main", main)));
        p = p.with("switch", self.small_items("start-switch", vec![self.small("games", "switch-game", Some(Sign::Swap))]));
        // alone nobody needs to see who is here
        if w.people.len() > 1 || w.together() {
            p = p.with("people", Body::Party(self.party()));
        }
        self.versioned(p).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// With the line that says which version this is, on both pages of our menus for the games, and what somebody has to read.
    fn versioned(&self, p: Page) -> Page {
        let w = &self.world;
        let of = || Item { id: self.id("which-version"), ..named(self.small("news", "news", None), &format!("{} {} {}", self.t("name"), w.version, self.t("alpha"))) };
        let rank = if !w.first && (w.is_new() || w.is_unread()) { Rank::Main } else { Rank::Small };
        let news = self.start_news().map(|i| Item { rank, ..i });
        let all: Vec<Item> = (!w.version.is_empty()).then(of).into_iter().chain(news).collect();
        if all.is_empty() { p } else { p.with("news", self.small_items("start-news", all)) }
    }

    /// How many friends are there now; empty if none is.
    fn friends_here(&self) -> Rc<str> {
        let all = self.world.online.friends.iter().filter(|f| f.state != Presence::Offline).count();
        if all > 0 { all.to_string().into() } else { "".into() }
    }

    /// The same for all games together: as long as no game is here.
    pub(crate) fn start_plain(&self) -> Page {
        self.like_the_other(|single| self.start_plain_as(single))
    }

    fn start_plain_as(&self, single: bool) -> Page {
        let (w, can) = (&self.world, &self.world.can);
        let of = |name: &str, word: &str| Item { rank: Rank::Normal, ..self.small(name, word, SIGNS.iter().find(|s| s.0 == name).map(|s| s.1)) };
        let alone = w.people.len() < 2 && !w.together() && !self.keeps_places();
        if single {
            let here = |name: &str| name != "generator" || can.generator && !self.games_with_maps().is_empty();
            let ways = [("campaigns", "campaigns"), ("maps", "original-maps"), ("generator", "generator")];
            return self.single(ways.into_iter().filter(|x| here(x.0)).map(|x| of(x.0, x.1)).collect(), alone);
        }
        let mut main = Vec::new();
        if let Some(last) = self.last() {
            main.push(Item { note: Menu::line(&[&last.title, &last.note]).into(), pic: self.last_picture(), ..of("continue", "continue") });
        }
        if w.have().is_empty() {
            // nothing can be played before
            let (note, help) = (self.t("files-missing"), plain(&self.t("files-how")));
            main.push(Item { note: note.into(), help: help.into(), sign: Some(Sign::Search), ..of("files", "files") });
        }
        if !self.all_lessons().is_empty() {
            let note = if self.last().is_none() { self.t("tutorial-new") } else { String::new() };
            main.push(Item { note: note.into(), ..of("tutorial", "lessons") });
        }
        main.push(of("single", "original-alone"));
        main.extend(self.test_match(Rank::Normal));
        if can.lan || can.public || can.code {
            main.push(of("online", "original-multi"));
        }
        main.push(of("saves", "load-short"));
        if let Some(i) = main.first_mut() {
            i.first = true;
        }
        main.push(self.small("behind:support", "support", Some(Sign::Ask)));
        main.push(self.small("options", "options", Some(Sign::Gear)));
        if can.editor {
            main.push(self.small("editor", "editor-short", Some(Sign::Brush)));
        }
        let more = self.seldom();
        let names: Vec<&str> = more.iter().map(|i| &*i.name).collect();
        main.push(Item { help: names.join(" · ").into(), ..self.small("extras", "extras", Some(Sign::Menu)) });
        if can.quit {
            main.push(Item { rank: Rank::Normal, ..self.small("quit", "quit", Some(Sign::Cross)) });
        }
        let mut p = Page::new("start", "start", &self.t("name")).with("main", Body::Items(Items::new("start-main", main)));
        if !alone {
            p = p.with("people", Body::Party(self.party()));
        }
        if let Some(n) = self.start_news() {
            let rank = if !w.first && w.is_new() { Rank::Main } else { Rank::Small };
            p = p.with("news", self.small_items("start-news", vec![Item { rank, ..n }]));
        }
        // (everything that explains the games is behind one button)
        p.with("support", self.small_items("start-support", self.support())).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// What is behind "Single player", and the way back.
    fn single(&self, mut all: Vec<Item>, alone: bool) -> Page {
        let w = &self.world;
        if let Some(i) = all.first_mut() {
            i.first = true;
        }
        if w.only.is_some() {
            // (everything else stands on the first page, and nothing moves: what is at its lower edge is here, too)
            all.extend(self.tried_out().filter(|_| self.is_page_of_four()));
        } else {
            let ways = [("people", alone, Sign::Person), ("honours", !w.honours.is_empty(), Sign::Star), ("minds", w.can.minds, Sign::Computer)];
            all.extend(ways.into_iter().filter(|x| x.1).map(|(name, _, sign)| self.small(name, name, Some(sign))));
        }
        all.push(Item { rank: Rank::Normal, ..self.small("back", "back", Some(Sign::Left)) });
        let p = Page::new("start", "start", &self.t("original-alone")).with("main", Body::Items(Items::new("start-single", all)));
        let p = if w.only.is_some() { self.versioned(p) } else { p };
        p.with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// What can be tried out in Settlers IV for now, small and with a word about that.
    fn tried_out(&self) -> Option<Item> {
        self.showcase(Rank::Small).map(|i| Item { sign: Some(Sign::Trial), note: self.t("alpha").into(), ..i })
    }

    /// Whoever plays and their friends have one page.
    pub(crate) fn has_profile(&self) -> bool {
        self.world.only.is_some()
    }

    /// Our menu for a game has its help on a page behind the options ([`Menu::to_help`]).
    pub(crate) fn has_help_page(&self) -> bool {
        self.world.only.is_some() && self.world.over.is_none()
    }

    /// The way there, for the page of the options.
    pub(crate) fn to_help(&self) -> Option<Item> {
        self.has_help_page().then(|| self.small("extras", "support", Some(Sign::Ask)))
    }

    /// The computer players somebody makes have their page behind the options there, for whoever wants to see what is
    /// still being tried out.
    pub(crate) fn to_minds(&self) -> Option<Item> {
        (self.world.only.is_some() && self.world.can.minds && self.experiments()).then(|| self.small("minds", "minds", None))
    }

    /// Everything that explains the game, whom to tell about mistakes and whose work all of this is: in three groups, and below
    /// them what is new in this version.
    pub(crate) fn support_page(&self, g: GameId) -> Page {
        let film = self.world.games.iter().any(|x| x.tag == tag(g) && x.intro);
        let one = |name: &str, word: &str, sign: Sign, note: &str| Item { note: self.t(note).into(), ..self.small(name, word, Some(sign)) };
        let learn = [
            self.lessons(g).map(|_| one("tutorial", "lessons", Sign::House, "original-tutorial-help")),
            self.start_entry(g, ("manual", "manual")).first().map(|_| one("manual", "manual", Sign::Layers, "support-manual")),
            Some(one("controls", "controls", Sign::Keyboard, "support-controls")),
        ];
        let ask = [Some(one("report", "report-bug", Sign::Flag, "support-report")), Some(one("discord", "discord", Sign::Talk, "support-discord"))];
        let about = [film.then(|| one("intro", "intro", Sign::Film, "support-intro")), Some(one("credits", "credits", Sign::Heart, "support-credits"))];
        let groups: [(&str, Vec<Item>); 3] = [("help-learn", learn.into_iter().flatten().collect()), ("help-ask", ask.into_iter().flatten().collect()), ("help-game", about.into_iter().flatten().collect())];
        let (mut all, mut heads) = (Vec::new(), Vec::new());
        for (name, items) in groups {
            heads.push((all.len(), self.t(name).into()));
            all.extend(items);
        }
        let mut p = Page::new("extras", "extras", &self.t("support")).with("main", Body::Items(Items { heads: heads.into(), ..Items::new("extras-main", all) }));
        if let Some((version, text)) = self.newest_lines(g) {
            p = p.with("story", Body::Story { title: self.tw("news-new", &[("version", version)]).into(), text: text.into(), pic: None });
        }
        p.with("act", self.small_items("extras-news", vec![self.small("news", "news-everything", None)])).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// How to play, what is new and whom to talk to, and whose work it is.
    fn support(&self) -> Vec<Item> {
        let have = !self.world.have().is_empty();
        let ways = [
            ("book", "book", Sign::Ask, self.has_book()),
            ("controls", "controls", Sign::Keyboard, true),
            ("chains", "chains", Sign::Leads, have),
            ("report", "report-bug", Sign::Flag, true),
            ("news", "news", Sign::Star, true),
            ("discord", "discord", Sign::Talk, true),
        ];
        let way = |(name, word, sign, _): (&str, &str, Sign, bool)| {
            let note = self.t(&format!("support-{name}")).into();
            let help = self.known(&format!("{name}-help"), &[]).unwrap_or_default().into();
            Item { rank: Rank::Normal, note, help, ..self.small(name, word, Some(sign)) }
        };
        let mut support: Vec<Item> = ways.into_iter().filter(|w| w.3).map(way).collect();
        support.push(self.small("credits", "credits", Some(Sign::Heart)));
        support
    }

    /// An entry of the main menu, or none.
    fn start_entry(&self, g: GameId, (what, word): (&str, &str)) -> Vec<Item> {
        let (w, can) = (&self.world, &self.world.can);
        let entry = |t: &str| Item { rank: Rank::Normal, ..self.small(t, word, None) };
        match what {
            "continue" => {
                let Some(last) = self.last() else { return Vec::new() };
                let save = w.saves.iter().find(|s| last.save.as_ref() == Some(&s.id));
                // (the last game may have been another one)
                if save.is_some_and(|s| !s.games.iter().any(|g| self.shows(*g))) {
                    return Vec::new();
                }
                let all = Menu::line(&[&last.title, &last.note]);
                vec![Item { note: last.title.as_str().into(), help: all.into(), pic: save.and_then(|s| self.pic(s.picture.clone()?)), ..entry(what) }]
            }
            "tutorial" if self.lessons(g).is_none() => Vec::new(),
            "online" if !(can.lan || can.public || can.code) => Vec::new(),
            "editor" if !can.editor => Vec::new(),
            "generator" if !can.generator || self.games_with_maps().is_empty() => Vec::new(),
            "manual" if !w.games.iter().any(|x| x.tag == tag(g) && x.manual) => Vec::new(),
            _ => vec![entry(what)],
        }
    }

    /// "Single player" on the start page, and back from there: another list of entries at the same place.
    pub(crate) fn open_single(&mut self, ui: &mut Ui, seat: usize, on: bool) {
        self.at.single = on;
        self.refresh(ui);
        let next = match self.shown().part("main") {
            Some(Body::Items(i)) if on => i.items.first().map(|i| i.id),
            _ => Some(self.id("single")),
        };
        ui.focus(seat, next.unwrap_or(BACK), 0);
    }

    /// The lessons of every game that has some and is here: IV first, as most people begin there.
    pub(crate) fn all_lessons(&self) -> Vec<&wusel_catalog::Campaign> {
        let mut all: Vec<_> = self.world.campaigns.iter().filter(|c| c.kind == Kind::Tutorial && c.ready() && self.world.offers(&c.source)).collect();
        let first = self.own_game().map(tag);
        all.sort_by_key(|c| (first != Some(&*c.source), ["s4", "s3", "s2", "s1", "wl"].iter().position(|t| *t == c.source).unwrap_or(9)));
        all
    }

    /// "Tutorial": straight to the lessons, or to a list of them where several games have some.
    pub(crate) fn open_lessons(&mut self, ui: &mut Ui) {
        let own = self.world.only.map(|g| self.lessons(g).into_iter().collect());
        let ids: Vec<String> = own.unwrap_or_else(|| self.all_lessons()).into_iter().map(|c| c.id.clone()).collect();
        match &ids[..] {
            [] => {}
            [id] => self.open_campaign(ui, id),
            _ => {
                (self.at.lessons, self.at.campaigns) = (true, Default::default());
                self.open(ui, "campaigns");
            }
        }
    }
}
