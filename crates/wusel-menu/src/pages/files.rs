// SPDX-License-Identifier: GPL-3.0-or-later

//! The games: which ones are here, how to add one, where to get one. As long
//! as there is none, this is the first page people see.

use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
    thanks::SHOPS,
    words::plain,
    world::*,
};
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

/// Of the explanation behind "How?".
const STEPS: usize = 3;
/// So many odd files are named.
const ODD: usize = 6;

impl Menu {
    /// The files of a free game among the things to load.
    fn free_data(&self, t: &str) -> Option<&Offer> {
        self.world.library.iter().find(|o| o.kind == OfferKind::Data && o.tag == t).filter(|_| self.world.can.library)
    }

    pub(super) fn game_files(&self, t: &str) -> GameFiles {
        let found = self.world.games.iter().find(|g| g.tag == t).cloned();
        found.unwrap_or_else(|| GameFiles { tag: t.into(), ..GameFiles::default() })
    }

    /// Before the page is shown: a game that is there but cannot be played is
    /// what people want to know about.
    pub(crate) fn first_game(&mut self) {
        let of = |bad: fn(&GameFiles) -> bool| self.world.games.iter().find(|g| bad(g) && self.world.offers(&g.tag));
        let broken = of(|g| g.problem.is_some()).or_else(|| of(|g| g.incomplete.is_some()));
        self.at.files = broken.map_or_else(String::new, |g| format!("folder:{}", g.tag));
    }

    /// Games have come, or the player has said where they are: the page about
    /// them shows how things stand.
    pub fn games_found(&mut self, ui: &mut Ui) {
        self.first_game();
        self.look_at_copies();
        self.refresh(ui);
    }

    /// The game that is shown, if it is one of them and not all.
    fn shown_game(&self) -> Option<GameFiles> {
        let tag = self.at.files.strip_prefix("folder:").and_then(|t| self.tags().find(|x| *x == t))?;
        Some(self.game_files(tag))
    }

    fn file_items(&self) -> Items {
        let chosen = self.tags().position(|t| self.at.files.strip_prefix("folder:") == Some(t));
        Items { chosen, ..Items::new("file-list", self.tags().map(|t| self.game_row(t)).collect()) }
    }

    /// What this is about, as long as there is no game.
    fn hello(&self) -> String {
        let free = self.world.offers("wl").then(|| self.t("files-hello-free"));
        [self.t("files-hello")].into_iter().chain(free).collect::<Vec<_>>().join(" ")
    }

    /// How it is with one game.
    pub(super) fn game_row(&self, t: &str) -> Item {
        let g = self.game_files(t);
        let free = self.free_data(t).map(|o| &o.state);
        let mut progress = None;
        let (note, sign) = match (&g.problem, &g.folder, free) {
            (Some(_), ..) => (self.t(if g.broken { "files-broken" } else { "files-problem" }), Sign::Cross),
            (None, Some(_), _) if g.incomplete.is_some() => (self.t("files-problem"), Sign::Check),
            (None, Some(_), _) => (self.t("files-found"), Sign::Check),
            (.., Some(OfferState::Loading(part))) => {
                progress = Some(*part);
                (self.tw("loading-part", &[("part", &format!("{:.0}", part * 100.0))]), Sign::Down)
            }
            (.., Some(_)) => (self.t("files-free"), Sign::Down),
            _ => (self.t("files-lacking"), Sign::Lock),
        };
        let name = self.t(&format!("game-{t}"));
        Item { badge: badge(t).into(), note: note.into(), progress, sign: Some(sign), ..Item::new(self.id(&format!("folder:{t}")), &name) }
    }

    /// What people do when their game is not here yet.
    fn way(&self) -> String {
        let can = &self.world.can;
        self.t(match () {
            _ if self.world.no_access => "files-access-text",
            _ if can.phone => "files-phone",
            _ if can.folders => "files-help",
            _ => "files-type-help",
        })
    }

    /// Title and text about one game, or about all.
    pub(super) fn file_story(&self, shown: Option<&GameFiles>) -> (String, String) {
        let Some(g) = shown else {
            let have: Vec<String> = self.world.have().into_iter().map(|g| self.t(&format!("game-{}", tag(g)))).collect();
            if have.is_empty() {
                return (self.t("files-which"), format!("{}\n\n{}", plain(&self.hello()), plain(&self.way())));
            }
            let text = format!("{}\n\n{}", self.tw("files-have", &[("games", &have.join(", "))]), self.t("files-more"));
            return (self.t("files-ready"), plain(&text));
        };
        let mut lines = Vec::new();
        if let Some(why) = g.problem.as_ref().or(g.incomplete.as_ref()) {
            lines.extend([plain(why), String::new()]);
        }
        if let Some(folder) = &g.folder {
            lines.push(plain(&g.edition));
            lines.push(plain(&folder.display().to_string()));
        } else if let Some(o) = self.free_data(&g.tag) {
            if let OfferState::Failed(why) = &o.state {
                lines.push(format!("*{}*", plain(&self.tw("download-failed", &[("why", why)]))));
            }
            lines.push(plain(&self.t(&format!("files-text-{}", g.tag))));
            lines.push(String::new());
            // whose work it is and how much there is to load
            if !o.authors.is_empty() {
                lines.push(plain(&self.tw("by", &[("name", &o.authors.join(", "))])));
            }
            lines.extend(o.licence.as_ref().map(|l| plain(&self.tw("licence", &[("name", l)]))));
            lines.push(plain(&self.tw("from-site", &[("site", &o.site)])));
        } else {
            lines.push(plain(&self.t(&format!("files-text-{}", g.tag))));
            lines.push(String::new());
            lines.push(plain(&self.way()));
        }
        // a game nobody knows the edition of
        if lines.first().is_some_and(String::is_empty) {
            lines.remove(0);
        }
        (self.t(&format!("game-{}", g.tag)), lines.join("\n"))
    }

    /// Files of a game are not as in any edition we know: whoever goes on with them is asked no more, until they change again.
    pub fn tell_odd(&mut self, ui: &mut Ui) {
        if !self.sheets.is_empty() {
            return;
        }
        let Some(odd) = self.world.odd.clone() else { return };
        if (self.page() != "start" || self.world.first) && !self.tells_odd_here(&odd.folder) {
            return;
        }
        if odd.copy && !odd.hd {
            // (nobody can play with it, and the other games can be played: it is not said again)
            self.world.odd = None;
            self.out(Out::OddTold(false));
            // (there its line says so, and has the way out)
            if self.page() != super::bought::KIND {
                self.original_missing(ui, &odd.tag);
            }
            return;
        }
        // (the whole list only for whoever wants to see it)
        let some = |all: &[String], most: usize| {
            let more = all.len().saturating_sub(most);
            let names = all.iter().take(most).cloned().collect::<Vec<_>>().join(", ");
            if more > 0 { format!("{names} {}", self.tw("odd-more", &[("count", &more.to_string())])) } else { names }
        };
        let game = self.t(&format!("game-{}", odd.tag));
        let titled = |key: &str, text: &dyn Fn(usize) -> String, answers: &[&str]| {
            let all = (!odd.changed.is_empty() || !odd.missing.is_empty() || odd.maps.len() > ODD).then(|| text(usize::MAX));
            Question { title: self.tw(key, &[("game", &game)]), text: text(ODD), all, ..self.question("", "", answers) }
        };
        let maps = |most: usize| (!odd.maps.is_empty()).then(|| self.tw("odd-maps-text", &[("names", &some(&odd.maps, most))]));
        if odd.changed.is_empty() && odd.missing.is_empty() {
            // (nothing is wrong with the game itself)
            let q = titled("odd-maps", &|most| maps(most).unwrap_or_default(), &["ok", "odd-report"]);
            self.world.odd = None;
            self.out(Out::OddTold(false));
            return self.over(ui, None, Place::Center, Over::Ask(q, Then::OddMaps));
        }
        // (how many, and their names only for whoever wants to see them)
        let of = |word: &str, files: &[String], most: usize| {
            let says = || self.tw(word, &[("folder", &odd.folder), ("count", &files.len().to_string())]);
            (!files.is_empty()).then(|| if most == usize::MAX { format!("{}\n{}", says(), some(files, most)) } else { says() })
        };
        let text = |most: usize| {
            let mut lines: Vec<String> = of("odd-text", &odd.changed, most).into_iter().chain(of("odd-missing", &odd.missing, most)).collect();
            if !odd.lacks.is_empty() {
                lines.push(odd.lacks.iter().map(|l| self.t(&format!("odd-no-{l}"))).collect::<Vec<_>>().join("\n"));
            }
            // (only whoever has changed something wants to change it again)
            let what = match () {
                _ if odd.hd => self.t("broken-hd"),
                _ if odd.changed.is_empty() => self.t("odd-again"),
                _ => self.t("odd-ask"),
            };
            // (what can be done about our copy comes first)
            if odd.copy { lines.insert(0, what) } else { lines.push(what) }
            lines.extend(maps(most));
            lines.join("\n\n")
        };
        let (title, answers): (&str, &[&str]) = match () {
            _ if odd.hd => ("broken-hd-title", &["ok"]),
            _ if odd.changed.is_empty() => ("odd-less", &["setup-deep-other", "odd-check", "odd-go-on"]),
            _ => ("odd", &["setup-deep-other", "odd-check", "odd-go-on"]),
        };
        let q = titled(title, &text, &answers[..answers.len().min(if odd.may_go_on { 3 } else { 2 })]);
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Odd));
    }

    /// What they have said to it.
    pub(super) fn odd_answered(&mut self, ui: &mut Ui, answer: usize) {
        let Some(odd) = self.world.odd.clone() else { return };
        let page = format!("folder:{}", odd.tag);
        match (odd.copy, answer) {
            // (nobody can play with it, and the other games can be played: it is not said again)
            (true, _) => {
                self.world.odd = None;
                return self.out(Out::OddTold(false));
            }
            (false, 0) if self.page() == super::bought::KIND => {
                self.way_taken(ui, &format!("where:{}", odd.tag));
                return;
            }
            (false, 0) => {}
            (false, 1) => {
                self.world.odd = None;
                return self.out(Out::Rescan);
            }
            _ => {
                self.world.odd = None;
                return self.out(Out::OddTold(true));
            }
        }
        self.open(ui, "files");
        self.at.files = page;
        self.refresh(ui);
    }

    /// To load a free game: with how much it is.
    fn get(&self, o: &Offer) -> Item {
        let name = self.tw("files-get", &[("game", &self.t(&format!("game-{}", o.tag)))]);
        let size = self.tw("files-size", &[("size", &self.megabytes(o.bytes))]);
        let note = if o.bytes > 0 { size.into() } else { "".into() };
        Item { sign: Some(Sign::Down), rank: Rank::Main, help: self.t("files-get-help").into(), note, ..Item::new(self.id("get"), &name) }
    }

    /// What can be done. `on`: "go on" is the first of it. `short`: a shop is
    /// only its name, the text beside it says what is sold there.
    pub(super) fn file_acts(&self, shown: Option<&GameFiles>, on: bool, short: bool) -> Vec<Item> {
        let (w, can) = (&self.world, &self.world.can);
        let here = shown.is_some_and(|g| g.folder.is_some());
        // (our copy cannot be played: the game has to come back, from wherever)
        let broken = shown.is_some_and(|g| g.broken);
        let mut act = Vec::new();
        if on {
            act.push(self.main("go-on", "files-go", Some(Sign::Right)));
        }
        if broken {
            act.push(self.main("rescan", "files-again", Some(Sign::Search)));
        }
        if let Some(o) = shown.filter(|_| !here).and_then(|g| self.free_data(&g.tag)) {
            let item = match o.state {
                OfferState::Loading(_) => self.main("cancel", "stop-loading", Some(Sign::Cross)),
                _ => Item { key: Some(wusel_input::action::Action::Extra), ..self.get(o) },
            };
            act.push(item);
        } else if w.no_access && !here {
            act.push(self.main("access", "files-access", Some(Sign::Check)));
        } else {
            // one that is found can only be found elsewhere
            let choose = |main: bool, name: &str, sign| {
                let key = if here && !broken { "files-other" } else if name == "type" { "folder-type" } else { "files-choose" };
                if main { self.main(name, key, sign) } else { self.small(name, key, sign) }
            };
            let main = act.is_empty() && (!here || shown.is_some_and(|g| g.problem.is_some())) && (shown.is_some() || w.have().is_empty());
            if can.folders {
                act.push(choose(main, "choose", Some(Sign::Search)));
                if !can.phone {
                    act.push(self.small("type", "folder-type", Some(Sign::Keyboard)));
                }
            } else {
                act.push(choose(main, "type", Some(Sign::Keyboard)));
            }
        }
        // nobody has to buy anything first
        let free = self.free_data("wl").filter(|o| w.offers("wl") && shown.is_none() && w.have().is_empty() && !matches!(o.state, OfferState::Loading(_)));
        act.extend(free.map(|o| self.get(o)));
        if let Some(g) = shown.filter(|g| !here || g.broken) {
            for (n, (_, shop, _)) in SHOPS.iter().enumerate().filter(|(_, s)| s.0 == g.tag) {
                let name = if short || g.tag == "wl" { shop.to_string() } else { self.tw("files-buy", &[("shop", shop)]) };
                let help = self.t("files-buy-help").into();
                act.push(Item { sign: Some(Sign::Globe), rank: Rank::Small, help, ..Item::new(self.id(&format!("shop:{n}")), &name) });
            }
        }
        if shown.is_some_and(|g| g.broken && g.made) {
            act.push(self.small("drop-copy", "files-drop", Some(Sign::Cross)));
        }
        act
    }

    pub(crate) fn files(&self) -> Page {
        let nothing = self.world.have().is_empty();
        let root = self.begins_with("files");
        let shown = self.shown_game();
        // where people look when what they came for is done
        let on = root && !nothing && shown.as_ref().is_none_or(|g| g.folder.is_some() && g.problem.is_none());
        let act = self.file_acts(shown.as_ref(), on, false);
        let first = act.first().map(|i| i.id).unwrap_or_default();
        let (title, text) = self.file_story(shown.as_ref());
        let mut more = vec![self.small("how", "files-way", None)];
        if !shown.as_ref().is_some_and(|g| g.broken) {
            more.push(self.small("rescan", "rescan", Some(Sign::Search)));
        }
        if root && !nothing {
            // graphics, maps and campaigns for them, and all games in one folder
            more.insert(0, self.small("sources", "files-others", None));
        }
        if root && !on {
            more.push(self.small("go-on", if nothing { "later" } else { "files-go" }, Some(Sign::Right)));
        }
        Page::new("files", "files", &self.t(if nothing { "welcome" } else { "files" }))
            .with("main", Body::Items(self.file_items()))
            .with("story", Body::Story { title: title.into(), text: text.into(), pic: None })
            .with("act", Body::Items(Items::new("files-act", act)))
            .with("more", self.small_items("files-more", more))
            .with("help", Body::Explain(2))
            .first(first)
    }

    pub(crate) fn on_files(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if !matches!(e.what, What::Press | What::More) {
            return;
        }
        let shown = self.shown_game();
        let tag = shown.as_ref().map_or_else(String::new, |g| g.tag.clone());
        let first = self.files().first;
        // pressed again: what the page suggests for it
        let mut name = std::rc::Rc::<str>::from(name);
        if name.starts_with("folder:") {
            if *name != *self.at.files || e.what == What::More {
                self.at.files = name.to_string();
                return;
            }
            name = self.name_of(first);
        }
        match &*name {
            "access" => self.out(Out::AskAccess),
            "choose" => self.out(Out::ChooseFolder(tag)),
            "type" => self.type_folder(ui, &tag),
            "rescan" => self.out(Out::Rescan),
            "drop-copy" => {
                let Some(g) = shown else { return };
                self.ask_drop(ui, &g);
            }
            "get" => {
                let tag = if tag.is_empty() { "wl" } else { &tag };
                let Some(id) = self.free_data(tag).map(|o| o.id.clone()) else { return };
                self.at.files = format!("folder:{tag}");
                // the page shows it at once
                if let Some(o) = self.world.library.iter_mut().find(|o| o.id == id) {
                    o.state = OfferState::Loading(0.0);
                }
                self.out(Out::Download(id));
            }
            "cancel" => {
                if let Some(id) = self.free_data(&tag).map(|o| o.id.clone()) {
                    self.out(Out::StopDownload(id));
                }
            }
            "how" => {
                let kind = if self.world.can.phone { "phone" } else { "desk" };
                let steps: Vec<String> = (1..=STEPS)
                    .map(|n| if kind == "phone" { self.t(&format!("files-phone-{n}")) } else { self.t(&format!("files-desk-{n}")) })
                    .collect();
                let q = Question { text: steps.join("\n\n"), ..self.question("files-way-title", "", &["ok"]) };
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Nothing));
            }
            "sources" => self.open(ui, "sources"),
            "go-on" if self.world.first => self.first_step(ui),
            "go-on" => self.open(ui, "start"),
            _ => {
                if let Some(s) = name.strip_prefix("shop:").and_then(|n| SHOPS.get(n.parse::<usize>().ok()?)) {
                    self.out(Out::Web(s.2.into()));
                }
            }
        }
    }

    /// Ask for the folder of a game as text (empty: of any), also where the
    /// system turned out to have no window for folders.
    pub fn type_folder(&mut self, ui: &mut Ui, tag: &str) {
        let g = self.game_files(tag);
        let now = g.folder.as_ref().map_or(String::new(), |f| f.display().to_string());
        // (or the program itself is to go somewhere)
        let setup = tag.starts_with("setup");
        let title = if tag.is_empty() { "files".to_string() } else { format!("game-{tag}") };
        let q = Question {
            title: self.t(if setup { "setup-folder" } else { &title }),
            input: Some((now, self.t("folder-hint"), 1000)),
            code: true,
            ..self.question("", if setup { "setup-folder-text" } else { "folder-text" }, &["cancel", "ok"])
        };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Folder(tag.into())));
    }
}
