// SPDX-License-Identifier: GPL-3.0-or-later

//! Which of the original games somebody wants to play, and the start page as
//! that game has it: its entries in its order, and what it never had behind
//! one more button.

use super::{
    named,
    rest::{MANNERS, OLD_MENU, OWN_MENU},
    shelf::is_strict,
};
use crate::{menu::Menu, out::Out, words::plain, world::*};
use wusel_catalog::campaigns::Kind;
use wusel_input::action::Action;
use wusel_match::GameId;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Ui, What},
};

/// The entries of a game's main menu: what they open, and the word on them.
type Entries = &'static [(&'static str, &'static str)];

/// As the games had them. `each`: one for every campaign; `packs`: one for every add-on and mission
/// CD; `single`: what one can play alone ([`alone`]).
fn of_the_original(g: GameId) -> Entries {
    match g {
        GameId::S4 => &[
            ("tutorial", "original-tutorial"),
            ("packs", ""),
            ("single", "original-alone"),
            ("online", "original-multi"),
            ("manual", "manual"),
            ("options", "options"),
            ("saves", "original-load"),
            ("credits", "original-credits"),
        ],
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

/// Their signs. (A house: one learns to build. The flag is that of the report below them.)
const SIGNS: [(&str, Sign); 5] = [
    ("tutorial", Sign::House),
    ("single", Sign::Person),
    ("online", Sign::Globe),
    ("continue", Sign::Play),
    ("saves", Sign::Save),
];

/// The games beside each other where one chooses: the two oldest and the free one that is like them,
/// then the others.
const BESIDE: [GameId; 5] = [GameId::S1, GameId::S2, GameId::Wl, GameId::S3, GameId::S4];

/// Whose interface somebody has after the first start who only taps a game: one of `MANNERS`.
const AT_FIRST: &str = OWN_MENU;

/// What is behind "Single player".
fn alone(g: GameId, tidy: bool) -> Entries {
    match g {
        _ if tidy => &[("campaigns", "campaigns"), ("maps", "original-maps"), ("generator", "generator")],
        GameId::S4 => &[("each", ""), ("free", "original-map")],
        GameId::Wl => &[("continue", "continue"), ("free", "original-new"), ("campaigns", "campaigns"), ("saves", "original-load")],
        _ => &[],
    }
}

impl Menu {
    /// The first questions are asked here: this page is one of them.
    fn asks(&self) -> bool {
        self.world.first && self.world.questions() == "games"
    }

    /// The game to begin with: the one whose menu it is or was, or the first that is here.
    fn at_home(&self) -> Option<GameId> {
        let here = |g: &GameId| self.world.originals.contains(g) && self.world.installed(tag(*g));
        self.world.only.into_iter().chain(self.world.home).chain(BESIDE).find(here)
    }

    /// Whose interface, one of `MANNERS`: `AT_FIRST`, until somebody answers. `None`: nobody is asked.
    fn whose(&self) -> Option<usize> {
        self.manner().map(|_| self.at.manner.or_else(|| MANNERS.iter().position(|m| m.0 == AT_FIRST)).unwrap_or(MANNERS.len() - 1))
    }

    /// Beside the games at the first start: whose interface, and what the program may do by itself.
    fn first_questions(&self, mut p: Page) -> Page {
        if let Some(at) = self.whose() {
            let item = |name: &str| Item {
                note: self.t(&format!("{name}-note")).into(),
                help: self.t(&format!("{name}-desc")).into(),
                ..Item::new(self.id(name), &self.t(&format!("{name}-short")))
            };
            // (what somebody has who only taps a game stands first. The old one is for few: it is among
            // the options)
            let mut all: Vec<usize> = (0..MANNERS.len()).rev().filter(|n| MANNERS[*n].0 != OLD_MENU).collect();
            all.sort_by_key(|n| MANNERS[*n].0 != AT_FIRST);
            let items = all.iter().map(|n| item(MANNERS[*n].0)).collect();
            p = p.with("manner", Body::Items(Items { chosen: all.iter().position(|n| *n == at), ..Items::new("manners", items) }));
        }
        let of = |k: &String| self.world.options.iter().find(|o| o.key == *k);
        let rules: Vec<Entry> = self.world.welcome.iter().filter_map(of).map(|o| self.option_entry(o, self.option_value(o))).collect();
        if !rules.is_empty() {
            let names: Vec<&str> = rules.iter().map(|e| &*e.name).collect();
            let what = Item { help: names.join(" · ").into(), ..self.small("behind:rules", "by-itself", Some(Sign::Gear)) };
            p = p.with("more", self.small_items("games-more", vec![what])).with("rules", Body::Options(rules.into()));
        }
        p
    }

    /// The first start is over with the choice of a game.
    fn begin_with(&mut self, ui: &mut Ui, g: GameId) {
        let whose = self.whose();
        self.world.home = Some(g);
        self.out(Out::Original(g));
        let own = whose.map_or(self.world.only.is_some(), |w| w + 1 < MANNERS.len());
        self.world.only = own.then_some(g);
        if !own {
            // (all games are there: the lists begin with this one)
            (self.at.campaigns.game, self.at.maps.list.game) = (tag(g).into(), tag(g).into());
        }
        // (who is content with what there is keeps it)
        let old = self.world.presets.get(self.world.preset).is_some_and(|p| p.base == 0);
        self.at.manner = whose.filter(|_| old);
        self.use_manner();
        if whose.is_some_and(|w| MANNERS[w].0 == OWN_MENU) {
            // the menu of the game, with everything else as in Modern
            self.set_option(ui, "menu", 0);
        }
        self.guests_changed();
        self.world.first = false;
        self.at.newcomer = true;
        self.out(Out::Welcomed);
        self.open(ui, "start");
    }

    pub(crate) fn games_page(&self) -> Page {
        let (asks, home) = (self.asks(), self.at_home());
        let own = self.switched("game_logos") == Some(true);
        let make = |g: &GameId| {
            let t = tag(*g);
            let there = self.world.installed(t);
            let item = Item {
                badge: badge(t).into(),
                // (its own name is made from its files; whatever has none gets a sign of ours)
                pic: if own && there { self.pic(Picture::Game(t.into())) } else { None }.or_else(|| self.pic(Picture::Sign(t.into(), there))),
                first: home == Some(*g),
                ..Item::new(self.id(&format!("look:{t}")), &self.t(&format!("game-{t}")))
            };
            match there {
                // (which edition it is makes no difference; the page of the sources says it)
                true => item,
                false => Menu::lock(Item { note: self.t("games-get").into(), help: self.t("games-lacking").into(), ..item }),
            }
        };
        let beside: Vec<GameId> = BESIDE.into_iter().filter(|g| self.world.originals.contains(g)).collect();
        let items: Vec<Item> = beside.iter().map(make).collect();
        // (at the first start nothing is chosen yet)
        let chosen = self.world.only.filter(|_| !asks).and_then(|g| beside.iter().position(|x| *x == g));
        let mut p = Page::new("games", "games", &self.t("games"))
            .note(&self.t(if asks { "games-first" } else { "games-text" }))
            .with("main", Body::Items(Items { chosen, ..Items::new("game-list", items) }));
        // (who wants everything as it was gets no picture of ours either)
        if !self.world.presets.get(self.world.preset).is_some_and(is_strict) {
            p = crate::choice::on_land(p);
        }
        if asks {
            return self.first_questions(p).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"));
        }
        if let Some(o) = self.guests() {
            p = p.with("guests", Body::Options(vec![self.option_entry(o, o.value)].into()));
        }
        // where the files of all of them are, and the page of the platform
        let mut more = vec![self.small("sources", "sources", Some(Sign::Layers))];
        if let Some((name, help)) = &self.world.extra {
            more.push(Item { help: help.as_str().into(), ..named(self.small("extra", "extra", Some(Sign::Globe)), name) });
        }
        p = p.with("more", self.small_items("games-more", more));
        p.with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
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

    pub(crate) fn on_games(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if let Some(key) = name.strip_prefix("opt:") {
            return self.turn_option(ui, key, &e.what);
        }
        if name == "extra" && e.what == What::Press {
            return self.out(Out::Extra);
        }
        if let Some(n) = MANNERS.iter().position(|m| m.0 == name).filter(|_| self.asks() && e.what == What::Press) {
            self.at.manner = Some(n);
            return self.refresh(ui);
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
        if self.asks() {
            return self.begin_with(ui, g);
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
        self.open(ui, "start");
    }

    /// The lessons of a game, if it has any.
    fn lessons(&self, g: GameId) -> Option<&wusel_catalog::Campaign> {
        self.world.campaigns.iter().find(|c| c.source == tag(g) && c.kind == Kind::Tutorial)
    }

    /// In the menu of an original game: few entries, all campaigns behind one button and all maps in
    /// one list. If not, everything is where that game had it.
    pub(crate) fn tidy(&self) -> bool {
        self.switched("menus_tidy").unwrap_or(true)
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
        let (w, can, tidy) = (&self.world, &self.world.can, self.tidy());
        let entry = |t: &str, word: &str| Item { rank: Rank::Normal, ..self.small(t, word, None) };
        if self.at.single && !alone(g, tidy).is_empty() {
            let all = alone(g, tidy).iter().flat_map(|e| self.start_entry(g, *e)).collect();
            return self.single(all, tidy, w.people.len() < 2 && !w.together());
        }
        if tidy {
            return self.start_tidy(g);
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
        let mut main: Vec<Item> = TIDY.iter().flat_map(|e| self.start_entry(g, *e)).collect();
        for i in &mut main {
            i.sign = SIGNS.iter().find(|s| i.id == self.id(s.0)).map(|s| s.1);
        }
        let place = |name: &str| main.iter().position(|i| i.id == self.id(name));
        // whoever has played goes on; whoever has not begins with the lessons
        let (last, lessons) = (place("continue"), place("tutorial"));
        if let Some(i) = lessons.filter(|_| last.is_none()).and_then(|n| main.get_mut(n)) {
            i.note = self.t("tutorial-new").into();
        }
        if let Some((i, last)) = last.and_then(|n| main.get_mut(n)).zip(w.last.as_ref()) {
            i.note = Menu::line(&[&last.title, &last.note]).into();
            // (for looks with room for it)
            i.pic = self.last_picture();
        }
        if let Some(i) = main.get_mut(last.unwrap_or(0)) {
            i.first = true;
        }
        main.push(self.small("behind:support", "support", Some(Sign::Ask)));
        main.push(self.small("options", "options", Some(Sign::Gear)));
        if can.editor && g != GameId::S1 {
            main.push(self.small("editor", "editor-short", Some(Sign::Brush)));
        }
        // (after a crash the news say so, larger)
        if !w.report.crashed {
            main.push(Item { help: self.t("report-help").into(), ..self.small("report", "report-open", Some(Sign::Flag)) });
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
        // a version that came while somebody played is said aloud; which one this is stands apart
        let this = || named(self.small("news", "news", None), &format!("{} {}", self.t("name"), w.version));
        let news = self.start_news().map(|i| Item { rank: if w.is_new() { Rank::Main } else { Rank::Small }, ..i });
        if let Some(n) = news.or_else(|| (!w.version.is_empty()).then(this)) {
            p = p.with("news", self.small_items("start-news", vec![n]));
        }
        let film = w.games.iter().any(|x| x.tag == tag(g) && x.intro);
        self.explained(p, self.start_entry(g, ("manual", "manual")), film)
    }

    /// The same for all games together, in the look whose first page is a painted place: whoever wants
    /// it plain ([`Menu::wants_plain`]) has the entries of a game's menu there.
    pub(crate) fn start_plain(&self) -> Page {
        let (w, can) = (&self.world, &self.world.can);
        let of = |name: &str, word: &str| Item { rank: Rank::Normal, ..self.small(name, word, SIGNS.iter().find(|s| s.0 == name).map(|s| s.1)) };
        let alone = w.people.len() < 2 && !w.together() && !self.keeps_places();
        if self.at.single {
            let here = |name: &str| name != "generator" || can.generator && !self.games_with_maps().is_empty();
            let ways = [("campaigns", "campaigns"), ("maps", "original-maps"), ("generator", "generator")];
            return self.single(ways.into_iter().filter(|x| here(x.0)).map(|x| of(x.0, x.1)).collect(), true, alone);
        }
        let mut main = Vec::new();
        if let Some(last) = &w.last {
            main.push(Item { note: Menu::line(&[&last.title, &last.note]).into(), pic: self.last_picture(), ..of("continue", "continue") });
        }
        if w.have().is_empty() {
            // nothing can be played before
            let (note, help) = (self.t("files-missing"), plain(&self.t("files-how")));
            main.push(Item { note: note.into(), help: help.into(), sign: Some(Sign::Search), ..of("files", "files") });
        }
        if !self.all_lessons().is_empty() {
            let note = if w.last.is_none() { self.t("tutorial-new") } else { String::new() };
            main.push(Item { note: note.into(), ..of("tutorial", "lessons") });
        }
        main.push(of("single", "original-alone"));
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
            let rank = if w.is_new() { Rank::Main } else { Rank::Small };
            p = p.with("news", self.small_items("start-news", vec![Item { rank, ..n }]));
        }
        self.explained(p, Vec::new(), false)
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
        if few {
            let ways = [("people", alone, Sign::Person), ("honours", !w.honours.is_empty(), Sign::Star), ("minds", w.can.minds, Sign::Computer)];
            all.extend(ways.into_iter().filter(|x| x.1).map(|(name, _, sign)| self.small(name, name, Some(sign))));
        }
        all.push(Item { rank: Rank::Normal, ..self.small("back", "back", Some(Sign::Left)) });
        let p = Page::new("start", "start", &self.t("original-alone")).with("main", Body::Items(Items::new("start-single", all)));
        p.with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// With everything that explains the games behind one button: how to play, then what is new and
    /// whom to talk to. `last`, a film and whose work it is stand small below.
    fn explained(&self, p: Page, last: Vec<Item>, film: bool) -> Page {
        let have = !self.world.have().is_empty();
        let ways = [
            ("book", "book", Sign::Ask, self.has_book()),
            ("controls", "controls", Sign::Keyboard, true),
            ("chains", "chains", Sign::Leads, have),
            ("report", "report-open", Sign::Flag, true),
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
        support.extend(film.then(|| self.small("intro", "intro", Some(Sign::Play))));
        support.push(self.small("credits", "credits", Some(Sign::Heart)));
        p.with("support", self.small_items("start-support", support)).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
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
                let Some(last) = &w.last else { return Vec::new() };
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
        let mut all: Vec<_> = self.world.campaigns.iter().filter(|c| c.kind == Kind::Tutorial && c.ready()).collect();
        all.sort_by_key(|c| ["s4", "s3", "s2", "s1", "wl"].iter().position(|t| *t == c.source).unwrap_or(9));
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
