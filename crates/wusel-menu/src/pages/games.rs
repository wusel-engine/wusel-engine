// SPDX-License-Identifier: GPL-3.0-or-later

//! Which of the original games somebody wants to play, and the start page as
//! that game has it: its entries in its order, and what it never had behind
//! one more button.

use super::{
    named,
    shelf::is_strict,
};
use crate::{
    menu::{Menu, Over, Question, Then},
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
    ui::{Event, Place, Ui, What},
};

/// The entries of a game's main menu: what they open, and the word on them.
type Entries = &'static [(&'static str, &'static str)];

/// As the games had them. `each`: one for every campaign; `packs`: one for every add-on and mission
/// CD; `single`: what one can play alone ([`alone`]).
fn of_the_original(g: GameId) -> Entries {
    match g {
        // (it has one menu, whatever is chosen: see [`Menu::tidy`])
        GameId::S4 => FOUR,
        GameId::S3 => &[
            ("tutorial", "original-tutorial"),
            ("campaigns", "campaigns"),
            ("packs", ""),
            ("free", "original-scenario"),
            ("online", "original-multi"),
            ("saves", "original-load"),
            ("options", "options"),
            ("credits", "original-credits"),
        ],
        GameId::S2 => &[
            ("each", ""),
            ("continue", "original-resume"),
            ("saves", "original-load"),
            ("free", "original-unlimited"),
            ("online", "original-multi"),
            ("options", "options"),
            ("editor", "editor"),
            ("credits", "original-credits"),
        ],
        GameId::Wl => &[
            ("tutorial", "original-tutorial"),
            ("single", "original-alone"),
            ("online", "original-multi"),
            ("replays", "replays"),
            ("editor", "editor"),
            ("options", "options"),
            ("credits", "original-credits"),
        ],
        GameId::S1 => &[
            ("tutorial", "original-tutorial"),
            ("campaigns", "campaigns"),
            ("free", "original-free"),
            ("online", "original-multi"),
            ("saves", "original-load"),
            ("options", "options"),
            ("credits", "original-credits"),
        ],
    }
}

/// Few entries, the same for all games: who plays now and then finds what they look for at once.
/// Everything else is on the page it belongs to.
const TIDY: Entries = &[
    ("tutorial", "lessons"),
    ("single", "original-alone"),
    ("online", "original-multi"),
    ("continue", "continue"),
    ("saves", "load-short"),
];

/// The same in our menu for a game: each has its place, which stays empty in a game without it, so that nothing moves from one
/// game to another. The last match stands beside them where there is room.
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

/// The first page of Settlers IV: whoever plays is at the top, then how to learn it, what to play, and right above the
/// way out what is seldom needed. Going on with the last match is the first line behind "Load game".
const FOUR: Entries = &[
    ("tutorial", "lessons"),
    ("campaigns", "campaigns"),
    ("maps", "original-alone"),
    ("online", "original-multi"),
    ("saves", "original-load"),
];

/// Their signs, for looks that show them.
const FOUR_SIGNS: [(&str, Sign); 5] =
    [("tutorial", Sign::House), ("campaigns", Sign::Flag), ("maps", Sign::Computer), ("online", Sign::Globe), ("saves", Sign::Save)];

/// Who made the finer pictures of Settlers IV, and where.
pub(crate) const HD: (&str, &str) = ("HD-Patch by WizzardMaker", "https://settlers4-hd.com/");

/// The games beside each other where one chooses. (Widelands is none of them: a match of Settlers II can
/// have its economy, and its own menu opens where its files are.)
const BESIDE: [GameId; 4] = [GameId::S1, GameId::S2, GameId::S3, GameId::S4];

/// Where a game is sold: with its makers first.
fn shops_of(t: &str) -> impl Iterator<Item = &'static (&'static str, &'static str, &'static str)> {
    let of = |own: bool| SHOPS.iter().filter(move |s| (s.1 == "Ubisoft") == own);
    of(true).chain(of(false)).filter(move |s| s.0 == t)
}

/// What is behind "Single player".
fn alone(g: GameId, tidy: bool) -> Entries {
    match g {
        _ if tidy => &[("campaigns", "campaigns"), ("maps", "original-maps"), ("generator", "generator")],
        GameId::S4 => &[("each", ""), ("free", "original-map")],
        GameId::Wl => &[("continue", "continue"), ("free", "original-new"), ("campaigns", "campaigns"), ("saves", "original-load")],
        _ => &[],
    }
}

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
        if self.page() == "files" && self.waits_for_grounds(ui, g) {
            return;
        }
        self.move_in(ui, g);
        self.dress(ui, true);
    }

    /// The first start is over with the choice of a game.
    fn first_step_with(&mut self, ui: &mut Ui, g: GameId) {
        self.move_in(ui, g);
        self.dress(ui, false);
    }

    /// The first menu opens, but not over a page in another look that is still being changed for it.
    fn dress(&mut self, ui: &mut Ui, by_itself: bool) {
        if self.world.dresses && ["files", "games"].contains(&self.page()) {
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

    /// The menu is that of this game. Whoever wants one for all games finds it among the options.
    fn move_in(&mut self, ui: &mut Ui, g: GameId) {
        if self.world.home.replace(g) != Some(g) {
            self.out(Out::Original(g));
        }
        // (what somebody has made their own, or somebody else decides, stays)
        let free = self.world.preset_fixed.is_none() && self.world.presets.get(self.world.preset).is_some_and(|p| p.built_in);
        let own = free || self.world.only.is_some();
        self.world.only = own.then_some(g);
        if free && self.world.options.iter().any(|o| o.key == "menu" && o.value != 0) {
            self.set_option(ui, "menu", 0);
        }
        if !own {
            // (all games are there: the lists begin with this one)
            (self.at.campaigns.game, self.at.maps.list.game) = (tag(g).into(), tag(g).into());
        }
        self.guests_changed();
    }

    pub(crate) fn games_page(&self) -> Page {
        let (asks, home) = (self.asks(), self.at_home());
        let make = |g: &GameId| {
            let t = tag(*g);
            let there = self.world.installed(t);
            let item = Item {
                badge: badge(t).into(),
                first: home == Some(*g),
                ..Item::new(self.id(&format!("look:{t}")), &self.t(&format!("game-{t}")))
            };
            if !there {
                return Menu::lock(Item { note: self.t("games-bought").into(), help: self.t("games-lacking").into(), ..item });
            }
            // (its name is made from the player's files; whatever has none there gets a sign of ours)
            let own = self.pic(Picture::Game(t.into()));
            let word = if is_on_trial(*g) { self.t("experimental") } else { String::new() };
            // (that it is being tried out stands on a ribbon across the picture of its name)
            let note = if own.is_some() { String::new() } else { word.clone() };
            let help = Menu::line(&[&item.name, &word]);
            Item { pic: own.or_else(|| self.pic(Picture::Sign(t.into(), true))), note: note.into(), help: help.into(), ..item }
        };
        let beside: Vec<GameId> = BESIDE.into_iter().filter(|g| self.world.originals.contains(g)).collect();
        let items: Vec<Item> = beside.iter().map(make).collect();
        let shops: Vec<Item> = beside.iter().filter(|g| !self.world.installed(tag(**g))).filter_map(|g| self.sold(tag(*g))).collect();
        // (at the first start nothing is chosen yet)
        let chosen = self.world.only.filter(|_| !asks).and_then(|g| beside.iter().position(|x| *x == g));
        let mut p = Page::new("games", "games", &self.t("games")).with("main", Body::Items(Items { chosen, ..Items::new("game-list", items) }));
        if !shops.is_empty() {
            p = p.with("shops", self.small_items("game-shops", shops));
        }
        // (who wants everything as it was gets no picture of ours either)
        if !self.world.presets.get(self.world.preset).is_some_and(is_strict) {
            p = crate::choice::with_town(p);
        }
        let quit = self.world.can.quit.then(|| self.small("quit", "quit", Some(Sign::Cross)));
        let mut more: Vec<Item> = Vec::new();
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
        more.extend(quit);
        p = p.with("more", self.small_items("games-more", more));
        self.versioned(p).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// Where a game that is not here can be bought, if it is sold.
    fn sold(&self, t: &str) -> Option<Item> {
        let names: Vec<&str> = shops_of(t).map(|s| s.1).collect();
        let at = match names[..] {
            [] => return None,
            [one] => self.tw("games-buy-at", &[("shop", one)]),
            [one, other, ..] => self.tw("games-buy-or", &[("shop", one), ("other", other)]),
        };
        let help = self.t("files-buy-help").into();
        Some(Item { badge: badge(t).into(), note: at.into(), help, ..Item::new(self.id(&format!("buy:{t}")), &self.t("games-buy")) })
    }

    /// The page of the shop, or first the question which one.
    fn buy(&mut self, ui: &mut Ui, t: &str) {
        let shops: Vec<_> = shops_of(t).collect();
        if let [(_, _, page)] = shops[..] {
            return self.out(Out::Web((*page).into()));
        }
        let mut q = Question { title: self.t(&format!("game-{t}")), ..self.question("", "games-buy-where", &["cancel"]) };
        q.answers.extend(shops.iter().map(|s| s.1.to_string()));
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Shop(shops.iter().map(|s| s.2).collect())));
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
            self.at.pack = None;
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
        if let Some(t) = name.strip_prefix("buy:").filter(|_| e.what == What::Press) {
            return self.buy(ui, t);
        }
        if self.follow(ui, e, name) {
            return;
        }
        let Some(t) = name.strip_prefix("look:").filter(|_| e.what == What::Press) else { return };
        let Some(g) = self.world.originals.iter().copied().find(|g| tag(*g) == t) else { return };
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
            (self.at.pack, self.at.shelf) = (None, None);
        }
        self.out(Out::Original(g));
        self.open(ui, self.opening());
    }

    /// The lessons of a game, if it has any.
    fn lessons(&self, g: GameId) -> Option<&wusel_catalog::Campaign> {
        self.world.campaigns.iter().find(|c| c.source == tag(g) && c.kind == Kind::Tutorial)
    }

    /// In the menu of an original game: few entries, all campaigns behind one button and all maps in
    /// one list. If not, everything is where that game had it. (Settlers IV has one menu for everybody.)
    pub(crate) fn tidy(&self) -> bool {
        self.world.only == Some(GameId::S4) || self.switched("menus_tidy").unwrap_or(true)
    }

    /// The menu of the game is ours for it, and not made of its own pictures (as long as nobody can say).
    pub(crate) fn is_drawn(&self) -> bool {
        self.switched("menus_drawn").unwrap_or(false)
    }

    /// Whether a switch of the options is on; `None`: there is none.
    pub(crate) fn switched(&self, key: &str) -> Option<bool> {
        self.world.options.iter().find(|o| o.key == key).map(|o| o.value != 0)
    }

    /// The add-ons and mission CDs of a game that have campaigns here, in their order.
    fn packs(&self, g: GameId) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for c in self.world.campaigns.iter().filter(|c| c.source == tag(g) && c.installed) {
            if let Some(p) = &c.pack {
                let name = self.cat(p);
                if !all.contains(&name) {
                    all.push(name);
                }
            }
        }
        all
    }

    /// The campaigns of one add-on, or those of the game itself (`""`).
    pub(crate) fn in_pack<'a>(&'a self, g: GameId, pack: &'a str) -> impl Iterator<Item = &'a wusel_catalog::Campaign> {
        let of = move |c: &&wusel_catalog::Campaign| c.pack.as_ref().map_or(String::new(), |p| self.cat(p)) == pack;
        self.world.campaigns.iter().filter(move |c| c.source == tag(g) && c.kind != Kind::Tutorial).filter(of)
    }

    /// "Campaigns": all of them, or where the add-ons have their own entries those of the game.
    pub(crate) fn open_campaigns(&mut self, ui: &mut Ui) {
        let apart = self.world.alone().filter(|g| !self.tidy() && !self.packs(*g).is_empty() && of_the_original(*g).iter().any(|e| e.0 == "packs"));
        self.at.pack = apart.map(|_| String::new());
        self.at.lessons = false;
        self.open(ui, "campaigns");
    }

    /// An add-on: its campaigns, or the one it has.
    pub(crate) fn open_pack(&mut self, ui: &mut Ui, number: usize) {
        let Some(g) = self.world.only else { return };
        let Some(pack) = self.packs(g).get(number).cloned() else { return };
        let ids: Vec<String> = self.in_pack(g, &pack).filter(|c| c.ready()).map(|c| c.id.clone()).collect();
        if let [id] = &ids[..] {
            return self.open_campaign(ui, id);
        }
        self.at.pack = Some(pack);
        self.at.campaigns = Default::default();
        self.open(ui, "campaigns");
    }

    /// The start page of the menu of one game.
    pub(crate) fn start_of(&self, g: GameId) -> Page {
        // (the menu that Settlers IV had has no page behind its first one that looks like it)
        let two = self.tidy() && (g != GameId::S4 || self.is_drawn());
        self.like_the_other(two, |single| self.start_of_as(g, single))
    }

    /// The first page or the one behind "Single player" (`make(true)`), each with the other one beside it ([`Page::alike`])
    /// if there are `two` of them.
    fn like_the_other(&self, two: bool, make: impl Fn(bool) -> Page) -> Page {
        let single = self.at.single;
        let mut p = make(single);
        p.alike = two.then(|| Alike { page: Rc::new(make(!single)), leads: single });
        p
    }

    fn start_of_as(&self, g: GameId, single: bool) -> Page {
        let (w, can, tidy) = (&self.world, &self.world.can, self.tidy());
        let entry = |t: &str, word: &str| Item { rank: Rank::Normal, ..self.small(t, word, None) };
        if single && !alone(g, tidy).is_empty() {
            let all = alone(g, tidy).iter().flat_map(|e| self.start_entry(g, *e)).collect();
            return self.single(all, tidy, w.people.len() < 2 && !w.together());
        }
        if tidy {
            return if g == GameId::S4 && !self.is_drawn() { self.start_four() } else { self.start_tidy(g) };
        }
        let entries = of_the_original(g);
        let mut main: Vec<Item> = entries.iter().flat_map(|e| self.start_entry(g, *e)).collect();
        let in_main = |name: &str| entries.iter().any(|e| e.0 == name);
        let mut more = Vec::new();
        let mut add = |on: bool, name: &str, sign: Option<Sign>| {
            if on {
                more.push(self.small(name, name, sign));
            }
        };
        add(!in_main("replays"), "replays", None);
        add(can.ranked, "ranked", Some(Sign::Star));
        add(can.editor && !in_main("editor"), "editor", Some(Sign::Plus));
        add(true, "sources", None);
        add(can.minds, "minds", Some(Sign::Computer));
        add(!w.have().is_empty(), "chains", None);
        add(self.has_book(), "book", None);
        add(!w.honours.is_empty(), "honours", Some(Sign::Star));
        // alone nobody needs to see who is here
        let alone = w.people.len() < 2 && !w.together();
        add(alone, "people", Some(Sign::Person));
        add(w.games.iter().any(|x| x.tag == tag(g) && x.intro), "intro", None);
        add(!in_main("manual") && w.games.iter().any(|x| x.tag == tag(g) && x.manual), "manual", None);
        more.push(self.discord());
        more.push(self.small("report", "report", Some(Sign::Flag)));
        if !in_main("credits") {
            more.push(self.small("credits", "original-credits", None));
        }
        if let Some(o) = self.guests() {
            let on = o.value != 0;
            let note = self.t(if on { "on" } else { "off" });
            more.push(Item { note: note.into(), ..self.small("guests", "guests", on.then_some(Sign::Check)) });
        }
        more.push(self.small("games", "games", None));
        if let Some((name, help)) = &w.extra {
            more.push(Item { help: help.as_str().into(), ..named(self.small("extra", "extra", None), name) });
        }
        // (Settlers IV had no such entry: where all is as it was, it stands aside)
        let rank = if g == GameId::S4 { Rank::Small } else { Rank::Normal };
        main.push(Item { rank, ..entry("behind:more", "original-more") });
        if can.quit {
            main.push(entry("quit", "quit"));
        }
        // whoever has played goes on
        let first = main.iter().position(|i| i.id == self.id("continue")).unwrap_or(0);
        if let Some(i) = main.get_mut(first) {
            i.first = true;
        }
        let mut p = Page::new("start", "start", &self.t(&format!("game-{}", tag(g)))).with("main", Body::Items(Items::new("start-main", main)));
        if !alone {
            p = p.with("people", Body::Party(self.party()));
        }
        // (as the games do, it says which version it is)
        let version = || named(self.small("news", "news", None), &self.tw("version", &[("version", &self.world.version)]));
        if let Some(n) = self.start_news().or_else(|| (!self.world.version.is_empty()).then(version)) {
            p = p.with("news", self.small_items("start-news", vec![n]));
        }
        p.with("more", self.small_items("start-more", more)).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// The same with few entries: what one plays, a row of small ones, and the way out.
    fn start_tidy(&self, g: GameId) -> Page {
        let (w, can) = (&self.world, &self.world.can);
        let ours = self.is_drawn();
        let mut main: Vec<Item> = if ours {
            let of = |e: &(&str, &str)| match self.start_entry(g, *e) {
                all if all.is_empty() && e.0 == "tutorial" => {
                    // (its lessons are still to be made)
                    vec![Item { locked: true, rank: Rank::Normal, help: self.t("tutorial-later").into(), ..self.small("tutorial", "lessons", None) }]
                }
                all if all.is_empty() && e.0 != "continue" => vec![Item::new(Id::NONE, "")],
                all => all,
            };
            PLACES.iter().flat_map(of).collect()
        } else {
            TIDY.iter().flat_map(|e| self.start_entry(g, *e)).collect()
        };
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
        // (ours has little there: help is one step further, among the options)
        let editor = (can.editor && (ours || g != GameId::S1)).then(|| self.small("editor", "editor-short", Some(Sign::Brush)));
        let options = self.small("options", "options", Some(Sign::Gear));
        if ours {
            // (also beside those who play here together: it is the only way there; the number is that of the friends who are there)
            let name = w.people.first().map_or("", |p| p.name.trim());
            let me = Item { badge: self.friends_here(), note: name.into(), ..self.small("people", "profile-friends", Some(Sign::Person)) };
            main.extend([me].into_iter().chain(editor).chain([options]));
        } else {
            main.extend([self.small("behind:support", "support", Some(Sign::Ask)), options].into_iter().chain(editor));
        }
        if g == GameId::S4 && !ours {
            // (for now: see `Menu::open_showcase`; ours has it behind "Single player")
            main.extend(self.showcase(Rank::Small).map(|i| Item { sign: Some(Sign::Eye), ..i }));
        }
        // (after a crash the news say so, larger; in our menu both are among the help)
        if !ours && !w.report.crashed {
            main.push(Item { help: self.t("report-help").into(), ..self.small("report", "report-bug", Some(Sign::Flag)) });
        }
        if !ours && w.games.iter().any(|x| x.tag == tag(g) && x.intro) {
            main.push(self.small("intro", "intro", Some(Sign::Film)));
        }
        if can.quit {
            main.push(Item { rank: Rank::Normal, ..self.small("quit", "quit", Some(Sign::Cross)) });
        }
        let mut p = Page::new("start", "start", &self.t(&format!("game-{}", tag(g)))).with("main", Body::Items(Items::new("start-main", main)));
        p = p.with("switch", self.small_items("start-switch", vec![self.small("games", "switch-game", Some(Sign::Swap))]));
        // alone nobody needs to see who is here
        if w.people.len() > 1 || w.together() {
            p = p.with("people", Body::Party(self.party()));
        }
        if ours {
            return self.versioned(p).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"));
        }
        // a version that came while somebody played is said aloud, and what nobody has read
        let this = || named(self.small("news", "news", None), &format!("{} {}", self.t("name"), w.version));
        let news = self.start_news().map(|i| Item { rank: if !w.first && (w.is_new() || w.is_unread()) { Rank::Main } else { Rank::Small }, ..i });
        if let Some(n) = news.or_else(|| (!w.version.is_empty()).then(this)) {
            p = p.with("news", self.small_items("start-news", vec![n]));
        }
        self.explained(p, self.start_entry(g, ("manual", "manual")))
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

    /// The first page of Settlers IV ([`FOUR`]).
    fn start_four(&self) -> Page {
        let (w, can, g) = (&self.world, &self.world.can, GameId::S4);
        let mut main: Vec<Item> = FOUR.iter().flat_map(|e| self.start_entry(g, *e)).collect();
        for i in &mut main {
            i.sign = FOUR_SIGNS.iter().find(|s| i.id == self.id(s.0)).map(|s| s.1);
        }
        if let Some(i) = main.first_mut() {
            i.first = true;
            if self.last().is_none() && i.id == self.id("tutorial") {
                i.note = self.t("tutorial-new").into();
            }
        }
        // who plays: the name they have chosen, and how many friends are there
        let me = self.small("people", "profile", Some(Sign::Person));
        let me = match w.people.first().map(|p| p.name.trim()).filter(|n| !n.is_empty()) {
            Some(name) => named(me, &self.tw("profile-of", &[("name", name)])),
            None => me,
        };
        main.push(Item { badge: self.friends_here(), ..me });
        main.push(self.small("extras", "support", Some(Sign::Ask)));
        // (for now: see `Menu::open_showcase`)
        main.extend(self.showcase(Rank::Small).map(|i| Item { sign: Some(Sign::Eye), ..i }));
        if can.editor {
            main.push(self.small("editor", "editor", Some(Sign::Brush)));
        }
        main.push(self.small("options", "options", Some(Sign::Gear)));
        if can.quit {
            main.push(Item { rank: Rank::Normal, ..self.small("quit", "quit", Some(Sign::Cross)) });
        }
        let mut p = Page::new("start", "start", &self.t(&format!("game-{}", tag(g)))).with("main", Body::Items(Items::new("start-main", main)));
        p = p.with("switch", self.small_items("start-switch", vec![self.small("games", "switch-game", Some(Sign::Swap))]));
        if w.people.len() > 1 || w.together() {
            p = p.with("people", Body::Party(self.party()));
        }
        // which version this is leads to what is new in it; a newer one, or a crash, says so instead
        let this = || {
            let name = self.tw("changelog", &[("version", &w.version)]);
            let rank = if !w.first && w.is_unread() { Rank::Main } else { Rank::Small };
            Item { rank, ..named(self.small("news", "news", None), &name) }
        };
        let unread = self.tw("news-unread", &[("version", &w.version)]);
        let told = self.start_news().filter(|i| *i.name != *unread).map(|i| Item { rank: if !w.first && w.is_new() { Rank::Main } else { Rank::Small }, ..i });
        if let Some(n) = told.or_else(|| (!w.version.is_empty()).then(this)) {
            p = p.with("news", self.small_items("start-news", vec![n]));
        }
        // for a look that has a place for them: what friends see of whoever plays, whose program this is, and whose finer
        // pictures of the game these are (if it uses them)
        let hd = Item { rank: Rank::Small, help: HD.1.into(), ..Item::new(self.id("hd-patch"), HD.0) };
        let engine = Item { rank: Rank::Small, help: super::rest::OURS.into(), ..Item::new(self.id("engine"), "Wusel Engine") };
        let seen = w.online.seen.filter(|_| can.friends).map(|s| self.seen_item("seen-as", s));
        p.aside = seen.into_iter().chain([hd, engine]).collect();
        p.with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// How many friends are there now; empty if none is.
    fn friends_here(&self) -> Rc<str> {
        let all = self.world.online.friends.iter().filter(|f| f.state != Presence::Offline).count();
        if all > 0 { all.to_string().into() } else { "".into() }
    }

    /// "Help" on the first page of Settlers IV: a page of its own with everything that explains the game, whom to tell about
    /// mistakes, and whose work it is.
    pub(crate) fn support_of_four(&self) -> Page {
        let (w, g) = (&self.world, GameId::S4);
        let mut all = self.start_entry(g, ("manual", "manual"));
        let more = |name: &str, word: &str, on: bool| on.then(|| self.small(name, word, None));

        all.extend(more("controls", "controls", true));
        all.extend(more("report", "report-bug", true));
        all.extend(more("credits", "credits", true));
        all.extend(more("discord", "discord", true));
        all.extend(more("intro", "intro", w.games.iter().any(|x| x.tag == tag(g) && x.intro)));
        // (whoever looks for mistakes: only while the option for that is on)
        all.extend(self.test_match(Rank::Small));
        let plain = |i: Item| Item { sign: None, rank: Rank::Normal, note: "".into(), ..i };
        Page::new("extras", "extras", &self.t("support"))
            .with("main", Body::Items(Items::new("extras-main", all.into_iter().map(plain).collect())))
            .with("help", Body::Explain(2))
            .hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// The same for all games together, in the look whose first page is a painted place: whoever wants
    /// it plain ([`Menu::wants_plain`]) has the entries of a game's menu there.
    pub(crate) fn start_plain(&self) -> Page {
        self.like_the_other(true, |single| self.start_plain_as(single))
    }

    fn start_plain_as(&self, single: bool) -> Page {
        let (w, can) = (&self.world, &self.world.can);
        let of = |name: &str, word: &str| Item { rank: Rank::Normal, ..self.small(name, word, SIGNS.iter().find(|s| s.0 == name).map(|s| s.1)) };
        let alone = w.people.len() < 2 && !w.together() && !self.keeps_places();
        if single {
            let here = |name: &str| name != "generator" || can.generator && !self.games_with_maps().is_empty();
            let ways = [("campaigns", "campaigns"), ("maps", "original-maps"), ("generator", "generator")];
            return self.single(ways.into_iter().filter(|x| here(x.0)).map(|x| of(x.0, x.1)).collect(), true, alone);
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
        self.explained(p, Vec::new())
    }

    /// The first page of all games is a list of entries like that of one game.
    pub(crate) fn wants_plain(&self) -> bool {
        self.switched("front_page") == Some(false)
    }

    /// What is behind "Single player", and the way back. `few`: with what else is about playing alone.
    fn single(&self, mut all: Vec<Item>, few: bool, alone: bool) -> Page {
        let w = &self.world;
        if let Some(i) = all.first_mut() {
            i.first = true;
        }
        if few && self.has_help_page() {
            // (everything else stands on the first page, and nothing moves: what is at its lower edge is here, too)
            all.extend(self.tried_out().filter(|_| self.is_page_of_four()));
        } else if few {
            let ways = [("people", alone, Sign::Person), ("honours", !w.honours.is_empty() && !self.is_page_of_four(), Sign::Star), ("minds", w.can.minds, Sign::Computer)];
            all.extend(ways.into_iter().filter(|x| x.1).map(|(name, _, sign)| self.small(name, if name == "people" && self.is_page_of_four() { "profile" } else { name }, Some(sign))));
        }
        all.push(Item { rank: Rank::Normal, ..self.small("back", "back", Some(Sign::Left)) });
        let p = Page::new("start", "start", &self.t("original-alone")).with("main", Body::Items(Items::new("start-single", all)));
        let p = if few && self.has_help_page() { self.versioned(p) } else { p };
        p.with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// What can be tried out in Settlers IV for now, small and with a word about that.
    fn tried_out(&self) -> Option<Item> {
        self.showcase(Rank::Small).map(|i| Item { sign: Some(Sign::Trial), note: self.t("alpha").into(), ..i })
    }

    /// Whoever plays and their friends have one page.
    pub(crate) fn has_profile(&self) -> bool {
        self.is_page_of_four() || self.has_help_page()
    }

    /// With everything that explains the games behind one button: how to play, then what is new and
    /// whom to talk to. `last` and whose work it is stand small below.
    fn explained(&self, p: Page, last: Vec<Item>) -> Page {
        let support = self.support(last);
        p.with("support", self.small_items("start-support", support)).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// Our menu for a game has its help on a page behind the options ([`Menu::to_help`]).
    pub(crate) fn has_help_page(&self) -> bool {
        self.world.only.is_some() && self.world.over.is_none() && self.tidy() && self.is_drawn()
    }

    /// The way there, for the page of the options.
    pub(crate) fn to_help(&self) -> Option<Item> {
        self.has_help_page().then(|| self.small("extras", "support", Some(Sign::Ask)))
    }

    /// The computer players somebody makes have their page behind the options there, for whoever wants to see what is
    /// still being tried out.
    pub(crate) fn to_minds(&self) -> Option<Item> {
        let here = self.has_help_page() || self.is_page_of_four();
        (here && self.world.can.minds && self.experiments()).then(|| self.small("minds", "minds", None))
    }

    /// The same in our own menus: in three groups, and below them what is new in this version.
    fn our_support_page(&self, g: GameId) -> Page {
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

    /// All that explains the game, whom to tell about mistakes, the film it begins with and whose work all of this is.
    pub(crate) fn support_page(&self, g: GameId) -> Page {
        if self.is_ours() {
            return self.our_support_page(g);
        }
        let more = |i: Item, key: &str| Item { note: self.t(key).into(), ..i };
        let film = self.world.games.iter().any(|x| x.tag == tag(g) && x.intro).then(|| more(self.small("intro", "intro", Some(Sign::Film)), "support-intro"));
        let manual = self.start_entry(g, ("manual", "manual")).into_iter().map(|i| Item { sign: Some(Sign::Layers), ..more(i, "support-manual") });
        // (as few as in the menu Settlers IV had: how a match works is explained in the match, and the line with the version
        // leads to what is new)
        let elsewhere = ["book", "chains", "news"].map(|n| self.id(n));
        let mut all = self.support(manual.chain(film).collect());
        all.retain(|i| !elsewhere.contains(&i.id));
        if let Some(i) = all.last_mut() {
            i.note = self.t("support-credits").into();
        }
        // (each a field with its sign and what is behind it)
        let all = all.into_iter().map(|i| Item { rank: Rank::Small, ..i }).collect();
        Page::new("extras", "extras", &self.t("support"))
            .with("main", Body::Items(Items::new("extras-main", all)))
            .with("help", Body::Explain(2))
            .hint(Action::Confirm, &self.t("hint-choose"))
    }

    fn support(&self, last: Vec<Item>) -> Vec<Item> {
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
        support.extend(last.into_iter().map(|i| Item { rank: Rank::Small, ..i }));
        support.push(self.small("credits", "credits", Some(Sign::Heart)));
        support
    }

    /// An entry of the main menu, or several, or none.
    fn start_entry(&self, g: GameId, (what, word): (&str, &str)) -> Vec<Item> {
        let (w, can) = (&self.world, &self.world.can);
        let entry = |t: &str| Item { rank: Rank::Normal, ..self.small(t, word, None) };
        let called = |t: String, name: &str| Item { rank: Rank::Normal, ..named(self.small(&t, "campaigns", None), name) };
        let more = || w.has_guests().then(|| Item { rank: Rank::Normal, ..self.small("campaigns", "campaigns", None) });
        match what {
            "each" => {
                // (those of an add-on have its button, if there is one)
                let packs = of_the_original(g).iter().any(|e| e.0 == "packs");
                let all = w.campaigns.iter().filter(|c| c.source == tag(g) && c.kind != Kind::Tutorial && !(packs && c.pack.is_some()));
                all.map(|c| called(format!("campaign:{}", c.id), &self.cat(&c.title))).chain(more()).collect()
            }
            "packs" => self.packs(g).iter().enumerate().map(|(n, name)| called(format!("pack:{n}"), name)).collect(),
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
                (self.at.lessons, self.at.pack, self.at.campaigns) = (true, None, Default::default());
                self.open(ui, "campaigns");
            }
        }
    }
}
