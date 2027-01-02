// SPDX-License-Identifier: GPL-3.0-or-later

//! All campaigns of all games, and one of them with its missions.

use super::List;
use crate::{
    menu::{Menu, Over, Then},
    out::Out,
    words::plain,
    world::*,
};
use std::rc::Rc;
use wusel_catalog::{Campaign, Mission, Progress, campaigns::{Difficulty, Films, Kind, LAND}};
use wusel_input::action::Action;
use wusel_options::{BUILTIN, RECOMMENDED, VANILLA, VANILLA_PLUS};
use wusel_ui::{
    draw::Pic,
    node::{self, Fit, Id, Node, Sign, picture},
    page::*,
    ui::{Event, Place, Ui, What},
};

/// The campaign that is open.
#[derive(Default)]
pub struct Open {
    pub id: String,
    pub list: List,
    pub difficulty: Option<Difficulty>,
}

/// Which emblem stands for a campaign: that of its people, or what it is about.
pub(crate) fn emblem(c: &Campaign) -> &'static str {
    const PEOPLES: [&str; 12] =
        ["roman", "viking", "maya", "trojan", "dark", "egyptian", "asian", "amazon", "barbarians", "empire", "atlanteans", "frisians"];
    if c.kind == Kind::Tutorial {
        return "lessons";
    }
    // (the enemy gives this one its name, one plays several peoples)
    if c.id == "s4:dark" {
        return "dark";
    }
    if c.kind == Kind::Single && c.missions.len() == 1 {
        return "star";
    }
    if let Some(p) = PEOPLES.into_iter().find(|p| c.tribe.as_deref() == Some(p)) {
        return p;
    }
    match () {
        _ if c.missions.iter().any(|m| m.place.is_some()) => "world",
        _ if c.id.contains("conflict") => "swords",
        _ if c.kind != Kind::Main => "house",
        _ => "banner",
    }
}

/// Of all of them: how many missions are won, and how many there are.
fn count<'a>(progress: &Progress, all: impl IntoIterator<Item = &'a Campaign>) -> (usize, usize) {
    let of = |c: &Campaign| (c.missions.iter().filter(|m| progress.win(&c.id, &m.id).is_some()).count(), c.missions.len());
    all.into_iter().map(of).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
}

/// The campaigns that belong together: those of the game itself, of one add-on, or its lessons.
struct Pack<'a> {
    name: String,
    lessons: bool,
    all: Vec<&'a Campaign>,
}

/// A picture of which nothing is cut off, as large as its place.
fn whole(pic: Pic) -> Node {
    let mut n = picture(pic, 1.0, 1.0).fill();
    if let node::Kind::Picture { fit, radius, .. } = &mut n.kind {
        (*fit, *radius) = (Fit::Whole, 8.0);
    }
    n
}

/// Which of the five packs of Settlers IV it is, for a look that has the game's own pictures for them: the game itself, the Trojans,
/// the Mission CD, the New World, and the large campaigns. 0: none of them.
fn pack_number(c: &Campaign) -> usize {
    let is = |all: &[&str]| all.iter().any(|a| c.id.strip_prefix("s4:").is_some_and(|n| n.starts_with(a)));
    match () {
        _ if is(&["md2_"]) => 4,
        _ if is(&["xmd3_"]) => 5,
        _ if is(&["md_"]) => 3,
        _ if is(&["trojan", "ao_"]) => 2,
        _ if is(&["roman", "viking", "maya", "dark"]) => 1,
        _ => 0,
    }
}

impl Menu {
    /// Settlers IV shows first what the campaigns belong to, then the campaigns of one of these, then their missions.
    fn shows_packs(&self) -> bool {
        self.is_page_of_four() && self.at.pack.is_none() && !self.at.lessons && self.packs_shown().iter().filter(|p| !p.lessons).count() > 1
    }

    /// How strong the computer players of all campaigns are: chosen once, over the campaigns.
    pub(crate) fn level_of_campaigns(&self) -> Difficulty {
        let last = || self.world.progress.last.as_ref().and_then(|c| self.world.progress.campaigns.get(c)?.difficulty);
        self.at.level.or_else(last).filter(|d| *d != Difficulty::Hard).unwrap_or(Difficulty::Normal)
    }

    fn level_pick(&self) -> Pick {
        let all = [Difficulty::Easy, Difficulty::Normal];
        let at = all.iter().position(|d| *d == self.level_of_campaigns()).unwrap_or(1);
        self.pick("campaign-level", "campaign-level", all.iter().map(|d| self.cat(&d.text())).collect(), at)
    }

    /// The first page of the campaigns in Settlers IV.
    fn all_packs(&self) -> Page {
        let one = |p: Pack| {
            let (done, all) = count(&self.world.progress, p.all.iter().copied());
            let first = p.all.first()?;
            let ready = p.all.iter().any(|c| c.ready());
            let item = Item {
                // (our own menus show that as a bar, too)
                progress: (ready && self.is_drawn()).then(|| done as f32 / all.max(1) as f32),
                note: if ready { self.tw("missions-done", &[("done", &done.to_string()), ("n", &all.to_string())]) } else { self.t("files-missing") }.into(),
                pic: self.painting(first),
                badge: pack_number(first).to_string().into(),
                ..Item::new(self.id(&format!("pack:{}", p.name)), &if first.pack.is_none() { self.t("base-game") } else { p.name.clone() })
            };
            Some(if ready { item } else { Menu::lock(Item { help: self.campaign_missing(first).into(), ..item }) })
        };
        let items: Vec<Item> = self.packs_shown().into_iter().filter(|p| !p.lessons).filter_map(one).collect();
        let first = items.first().map(|i| i.id).unwrap_or_default();
        let p = Page::new("campaigns", "campaigns", &self.t("campaigns")).with("main", Body::Items(Items::new("campaign-packs", items)));
        // (our own menus ask for it beside the mission)
        let p = if self.is_drawn() { p.with("more", self.kept_progress()) } else { p.with("level", Body::Pick(self.level_pick())) };
        p.first(first)
            .hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// What is won, to a file and back.
    fn kept_progress(&self) -> Body {
        let more = [("keep-progress", Sign::Save), ("take-progress", Sign::Down)].map(|(n, sign)| self.small(n, n, Some(sign)));
        self.small_items("campaigns-more", more.into())
    }

    /// The campaigns that stand as tabs over the missions of one of them, in our own menu for Settlers IV: those of its pack.
    fn beside_campaign(&self, c: &Campaign) -> Vec<&Campaign> {
        if !self.is_page_of_four() || !self.is_drawn() || c.kind == Kind::Tutorial {
            return Vec::new();
        }
        let same = |o: &&Campaign| o.source == c.source && o.pack == c.pack && o.kind != Kind::Tutorial && o.ready();
        let all: Vec<&Campaign> = self.world.campaigns.iter().filter(same).collect();
        if all.len() > 1 { all } else { Vec::new() }
    }

    fn open_pack_of_four(&mut self, ui: &mut Ui, name: &str) {
        let Some(p) = self.packs_shown().into_iter().find(|p| p.name == name) else { return };
        let of = p.all.first().and_then(|c| c.pack.as_ref()).map_or(String::new(), |p| self.cat(p));
        let ready: Vec<String> = p.all.iter().filter(|c| c.ready()).map(|c| c.id.clone()).collect();
        let missing = p.all.first().filter(|_| ready.is_empty()).map(|c| format!("campaign:{}", c.id));
        if let Some(c) = missing {
            return self.on_campaigns(ui, &Event { seat: 0, page: self.top(), id: c.as_str().into(), index: 0, what: What::Press }, &c);
        }
        if self.is_drawn() {
            // (its campaigns are tabs over their missions: the one played last is open)
            let last = self.world.progress.last.as_ref().filter(|l| ready.contains(l));
            let Some(id) = last.or(ready.first()).cloned() else { return };
            self.at.campaigns.chosen = format!("pack:{name}");
            return self.open_campaign(ui, &id);
        }
        (self.at.pack, self.at.campaigns) = (Some(of), List::default());
        self.refresh(ui);
        ui.to_top();
    }

    /// What the campaigns of the game whose list is shown belong to, the lessons first. Nothing if all
    /// of them stand in one list: those of several games, a game with nothing to it, and where every
    /// add-on has an entry of its own on the first page.
    fn packs_shown(&self) -> Vec<Pack<'_>> {
        let game = self.game_of(&self.at.campaigns);
        if game.is_empty() || self.at.pack.is_some() || self.at.lessons || !self.tidy() {
            return Vec::new();
        }
        let mut packs: Vec<Pack> = Vec::new();
        for c in self.world.campaigns.iter().filter(|c| c.source == game) {
            let lessons = c.kind == Kind::Tutorial;
            let name = match &c.pack {
                _ if lessons => self.cat(&c.title),
                Some(p) => self.cat(p),
                None => self.t(&format!("game-{game}")),
            };
            match packs.iter_mut().find(|p| p.name == name) {
                Some(p) => p.all.push(c),
                None => packs.push(Pack { name, lessons, all: vec![c] }),
            }
        }
        // (the game itself, then what was added to it, in the order of the catalogue)
        packs.sort_by_key(|p| !p.lessons);
        if packs.len() > 1 { packs } else { Vec::new() }
    }

    /// Which of them is open: the one chosen here, else the one played last, else the game itself.
    fn pack_open(&self, packs: &[Pack]) -> usize {
        let chosen = self.at.shelf.as_ref().and_then(|s| packs.iter().position(|p| p.name == *s));
        let last = self.world.progress.last.as_ref();
        let played = || packs.iter().position(|p| !p.lessons && p.all.iter().any(|c| Some(&c.id) == last));
        chosen.or_else(played).or_else(|| packs.iter().position(|p| !p.lessons)).unwrap_or(0)
    }

    fn packs_pick(&self, packs: &[Pack], tabs: bool) -> Pick {
        let note = |p: &Pack| -> std::rc::Rc<str> {
            if !p.all.iter().any(|c| c.ready()) {
                return self.t("files-missing").into();
            }
            let (done, all) = count(&self.world.progress, p.all.iter().copied());
            let (n, done, all) = (p.all.len().to_string(), done.to_string(), all.to_string());
            match p.all.len() {
                1 => self.tw("missions-done", &[("done", &done), ("n", &all)]),
                _ => self.tw("pack-done", &[("campaigns", &n), ("done", &done), ("all", &all)]),
            }
            .into()
        };
        let names = packs.iter().map(|p| p.name.clone()).collect();
        let label = if tabs { "" } else { "add-on" };
        Pick { tabs, notes: packs.iter().map(note).collect(), ..self.pick("packs", label, names, self.pack_open(packs)) }
    }

    /// The painting of the game itself, if it has one, else our emblem.
    fn painting(&self, c: &Campaign) -> Option<Pic> {
        self.pic(if c.source == "s4" && c.installed { Picture::Painting(c.id.clone(), emblem(c)) } else { Picture::Emblem(emblem(c)) })
    }

    fn campaign_title(&self, c: &Campaign) -> String {
        let pack = c.pack.as_ref().map_or(String::new(), |p| self.cat(p));
        let title = self.cat(&c.title);
        if let (true, Some((_, own))) = (self.is_page_of_four(), title.split_once(": ")) {
            // (what it is stands on the page before)
            return own.into();
        }
        // some titles name their pack already, or the page does
        if title.contains(&pack) || self.at.pack.as_ref() == Some(&pack) { title } else { format!("{pack}: {title}") }
    }

    /// Its name in the list, where what it belongs to may stand beside it already.
    fn campaign_listed(&self, c: &Campaign) -> String {
        if self.packs_shown().is_empty() || self.is_page_of_four() { self.campaign_title(c) } else { self.cat(&c.title) }
    }

    fn campaign_missing(&self, c: &Campaign) -> String {
        if !c.installed {
            return self.tw("campaign-no-game", &[("game", &self.t(&format!("game-{}", c.source)))]);
        }
        // (what only one edition of Settlers IV has, and all of it is missing)
        if ["s4:md2_", "s4:xmd3_"].iter().any(|n| c.id.starts_with(n)) && c.missing.len() == c.missions.len() {
            return self.tw("campaign-edition", &[("edition", "History Edition")]);
        }
        let mut names: Vec<&str> = c.missing.iter().take(4).map(String::as_str).collect();
        if c.missing.len() > 4 {
            names.push("…");
        }
        self.tw("campaign-no-files", &[("files", &names.join(", "))])
    }

    /// Classic and Modern, by their numbers; exactly the original only while it counts (there is a switch for
    /// it among the options).
    fn campaign_presets(&self) -> Vec<usize> {
        let strict = (self.world.campaign_preset == VANILLA).then_some(VANILLA);
        [VANILLA_PLUS, RECOMMENDED].into_iter().chain(strict).collect()
    }

    /// One of them, for all campaigns at once.
    fn campaign_preset(&self) -> Pick {
        let all = self.campaign_presets();
        let now = self.world.campaign_preset.min(RECOMMENDED);
        let name = |n: &usize| format!("preset-{}", BUILTIN[*n]);
        let help = format!("{} {}", self.t(&format!("{}-desc", name(&now))), self.t("campaign-preset-help"));
        let at = all.iter().position(|n| *n == now).unwrap_or(0);
        Pick { help: help.into(), ..self.pick("preset", if self.is_page_of_four() { "map-presets" } else { "rules-word" }, all.iter().map(|n| self.t(&name(n))).collect(), at) }
    }

    pub(super) fn choose_campaign_preset(&mut self, n: usize) {
        self.world.campaign_preset = n;
        self.out(Out::CampaignPreset(n));
    }

    fn campaign_items(&self) -> Items {
        let l = &self.at.campaigns;
        self.kept("campaign-list", l, || {
            if self.at.lessons {
                return self.all_lessons().into_iter().map(|c| self.campaign_item(c)).collect();
            }
            // (in the menu of one game its lessons have their own button, or are the first of all)
            let own = |c: &Campaign| self.own_game().is_some_and(|g| tag(g) == c.source);
            let lesson = |c: &Campaign| own(c) && c.kind == Kind::Tutorial;
            let apart = |c: &Campaign| self.world.only.is_some() && lesson(c) && !self.tidy();
            let shown = |c: &&Campaign| self.lists(l, &c.source) && !apart(c);
            let mut packs = self.packs_shown();
            let mut all: Vec<&Campaign> = match (self.world.only, &self.at.pack) {
                _ if !packs.is_empty() => packs.swap_remove(self.pack_open(&packs)).all,
                (Some(g), Some(pack)) => self.in_pack(g, pack).collect(),
                _ => self.world.campaigns.iter().filter(shown).collect(),
            };
            // guests come after the game's own (in the menu of all games: after those of the game chosen
            // last), and last those of games that are not here
            all.sort_by_key(|c| (!c.ready(), !own(c), !lesson(c)));
            all.into_iter().map(|c| self.campaign_item(c)).collect()
        })
    }

    fn campaign_item(&self, c: &Campaign) -> Item {
        let (done, all) = count(&self.world.progress, [c]);
        let item = Item {
            // (whose they are has to be said only where there are several games)
            badge: if self.world.alone().is_some() { "" } else { badge(&c.source) }.into(),
            pic: self.painting(c),
            ..Item::new(self.id(&format!("campaign:{}", c.id)), &self.campaign_listed(c))
        };
        if !c.ready() {
            let note = self.t("files-missing");
            return Menu::lock(Item { note: note.into(), help: self.campaign_missing(c).into(), ..item });
        }
        let note = self.tw("missions-done", &[("done", &done.to_string()), ("n", &all.to_string())]);
        Item {
            note: note.into(),
            progress: Some(done as f32 / all.max(1) as f32),
            steps: Some((done as u16, all as u16)),
            sign: (done == all && all > 0).then_some(Sign::Check),
            ..item
        }
    }

    pub(crate) fn campaigns(&self) -> Page {
        if self.shows_packs() {
            return self.all_packs();
        }
        let l = &self.at.campaigns;
        let items = self.campaign_items();
        let (game, _) = self.game_tabs(&l.game, |t| self.world.campaigns.iter().any(|c| c.source == t));
        let pack = self.at.pack.as_ref().filter(|_| self.world.only.is_some());
        let title = self.t(if self.at.lessons { "original-tutorial" } else { "campaigns" });
        let base = self.t("base-game");
        let title = if pack.is_some_and(|p| p.is_empty()) && self.is_page_of_four() { base } else { title };
        let mut p = Page::new("campaigns", "campaigns", pack.filter(|p| !p.is_empty()).unwrap_or(&title));
        if !self.world.campaigns.iter().any(|c| self.world.offers(&c.source)) {
            return p.with("story", self.empty("campaigns-none", "campaigns-none-text"));
        }
        let seen = self.seen_row(&items, l).and_then(|n| self.campaign_named(&n));
        if pack.is_none() && !self.at.lessons {
            let packs = self.packs_shown();
            let tabs = self.world.alone().is_some();
            // (the way from tab to tab is that between the games where there are some)
            if !tabs || packs.is_empty() {
                p = p.with("game", Body::Pick(game));
            }
            if !packs.is_empty() {
                p = p.with("packs", Body::Pick(self.packs_pick(&packs, tabs)));
            }
        }
        p = p.with("main", Body::Items(items));
        if let Some(c) = seen {
            let mut text = c.story.as_ref().map_or(String::new(), |s| plain(&self.cat(s)));
            if !c.ready() {
                let missing = plain(&self.campaign_missing(c));
                text = format!("*{missing}*\n\n{}\n\n{text}", plain(&self.t("files-how")));
            }
            let pic = self.painting(c);
            p = p.with("story", Body::Story { title: self.campaign_listed(c).into(), text: text.trim().into(), pic });
        }
        // where somebody goes on: the one chosen before, else the campaign played last
        let last = self.world.progress.last.as_ref().map(|c| format!("campaign:{c}"));
        let last = Some(l.chosen.clone()).filter(|c| self.campaign_named(c).is_some()).or(last);
        // (among the lessons only one of them)
        let last = last.filter(|c| !self.at.lessons || self.all_lessons().iter().any(|l| c.strip_prefix("campaign:") == Some(&*l.id)));
        if self.is_page_of_four() {
            // (the rules stand before each mission, and what is kept of the progress on the page of the account)
            return p.first(last.map_or(Id::NONE, |l| self.id(&l))).hint(Action::Confirm, &self.t("hint-choose"));
        }
        p.with("preset", Body::Pick(Pick { key: Some(Action::Extra), ..self.campaign_preset() }))
            .with("more", self.kept_progress())
            .with("help", Body::Explain(2))
            .first(last.map_or(Id::NONE, |l| self.id(&l)))
            .hint(Action::Confirm, &self.t("hint-choose"))
    }

    fn campaign_named(&self, name: &str) -> Option<&Campaign> {
        let id = name.strip_prefix("campaign:")?;
        self.world.campaigns.iter().find(|c| c.id == id)
    }

    /// The one that is open.
    fn campaign_open(&self) -> Option<&Campaign> {
        self.world.campaigns.iter().find(|c| c.id == self.at.campaign.id)
    }

    /// Go to a campaign, for example the one of the match that was played.
    pub fn open_campaign(&mut self, ui: &mut Ui, id: &str) {
        let Some(c) = self.world.campaigns.iter().find(|c| c.id == id) else { return };
        let next = self.world.progress.next_mission(c).map(|n| format!("mission:{}", c.missions[n].id));
        let last = self.world.progress.campaigns.get(id).and_then(|p| p.difficulty);
        let normal = c.difficulties.contains(&Difficulty::Normal).then_some(Difficulty::Normal);
        let last = if self.is_page_of_four() { Some(self.level_of_campaigns()) } else { last };
        let difficulty = last.filter(|d| c.difficulties.contains(d)).or(normal).or(c.difficulties.first().copied());
        self.at.campaign = Open { id: id.into(), list: List { chosen: next.unwrap_or_default(), ..List::default() }, difficulty };
        self.open(ui, "campaign");
    }

    /// Which missions can be played. Started with `--debug` all of them: whoever looks for a mistake
    /// need not win their way to it, and nothing of that is kept.
    fn open_missions(&self, c: &Campaign) -> Vec<bool> {
        let mut open = self.world.progress.open_missions(c);
        if self.world.can.test_match {
            open.fill(true);
        }
        open
    }

    fn is_open(&self, c: &Campaign, mission: &str) -> bool {
        c.missions.iter().zip(self.open_missions(c)).any(|(m, open)| open && m.id == mission)
    }

    /// A mission nobody has won their way to: to play it all the same has to be said.
    fn ask_open(&mut self, ui: &mut Ui, mission: &str) {
        let Some(c) = self.campaign_open() else { return };
        let Some(m) = c.mission(mission) else { return };
        let text = format!("{}\n\n{}", self.t("mission-closed"), self.t("open-anyway-text"));
        let q = crate::menu::Question { title: self.cat(&m.title), text, ..self.question("", "", &["back", "open-all", "open-anyway"]) };
        let then = Then::OpenAnyway(c.id.clone(), mission.into());
        self.over(ui, None, Place::Center, Over::Ask(q, then));
    }

    pub(crate) fn open_anyway(&mut self, ui: &mut Ui, campaign: &str, mission: &str, all: bool) {
        let Some(c) = self.world.campaigns.iter().find(|c| c.id == campaign) else { return };
        let closed = c.missions.iter().zip(self.world.progress.open_missions(c)).filter(|(_, open)| !open);
        let missions: Vec<String> = closed.map(|(m, _)| m.id.clone()).filter(|m| all || m == mission).collect();
        self.world.progress.open_anyway(campaign, missions.iter().cloned());
        self.at.campaign.list.chosen = format!("mission:{mission}");
        self.out(Out::OpenAnyway { campaign: campaign.into(), missions });
        self.refresh(ui);
    }

    fn won_of(&self, c: &Campaign) -> Vec<String> {
        c.missions.iter().filter(|m| self.world.progress.win(&c.id, &m.id).is_some()).map(|m| m.id.clone()).collect()
    }

    fn mission_items(&self, c: &Campaign) -> Items {
        let open = self.open_missions(c);
        let on_land = |(x, y): (u16, u16)| (f32::from(x) / f32::from(LAND.0), f32::from(y) / f32::from(LAND.1));
        let make = |(n, m): (usize, &wusel_catalog::Mission)| {
            let win = self.world.progress.win(&c.id, &m.id);
            let mut note = m.tribe.as_ref().map_or(String::new(), |t| self.t(&format!("people-{t}")));
            if let Some(w) = win {
                let hard = w.difficulty.map_or(String::new(), |d| self.cat(&d.text()));
                let time = w.seconds.map_or(String::new(), |s| clock(s.into()));
                // the sign says that it is won
                note = Menu::line(&[&hard, &time]);
            }
            let missing = m.path().is_none();
            let films = self.films_of(c, m);
            let film = films.before || films.after;
            let item = Item {
                badge: (n + 1).to_string().into(),
                help: if film { Menu::line(&[&note, &self.t("mission-has-film")]).into() } else { "".into() },
                note: note.into(),
                pic: self.pic(Picture::Mission(c.id.clone(), m.id.clone())),
                sign: win.is_some().then_some(Sign::Check),
                steps: Some((u16::from(win.is_some()), 1)),
                mark: film.then_some(Sign::Play),
                place: m.place.map(on_land),
                outline: m.outline.iter().copied().map(on_land).collect(),
                ..Item::new(self.id(&format!("mission:{}", m.id)), &self.cat(&m.title))
            };
            match (open[n], missing) {
                // (a press asks whether to play it all the same)
                (false, _) => Menu::lock(Item { help: self.t("mission-closed").into(), ..item }),
                (_, true) => Menu::lock(Item { help: self.t("mission-no-file").into(), ..item }),
                _ => item,
            }
        };
        self.kept("mission-list", &self.at.campaign.list, || c.missions.iter().enumerate().map(make).collect())
    }

    pub(crate) fn campaign(&self) -> Page {
        let Some(c) = self.campaign_open() else {
            return Page::new("campaign", "campaign", &self.t("campaigns")).with("story", self.empty("campaigns-none", "campaigns-none-text"));
        };
        let l = &self.at.campaign.list;
        let items = self.mission_items(c);
        let mission = |name: &str| c.mission(name.strip_prefix("mission:")?);
        let seen = self.seen_row(&items, l).and_then(|n| mission(&n));
        let chosen = self.chosen_row(&items, l).and_then(|n| mission(&n));
        let first = chosen.map_or(String::new(), |m| format!("mission:{}", m.id));
        let (done, all) = count(&self.world.progress, [c]);
        let lessons = c.kind == Kind::Tutorial;
        let note = self.tw(if lessons { "lessons-done" } else { "missions-done" }, &[("done", &done.to_string()), ("n", &all.to_string())]);
        let mut p = Page::new("campaign", "campaign", &self.campaign_title(c)).note(&note).with("main", Body::Items(items));
        let about = c.story.as_ref().map_or(String::new(), |s| plain(&self.cat(s)));
        p.about = Some(About { text: about.into(), pic: self.painting(c) });
        if self.is_page_of_four() && c.installed {
            // (who tells of it stands beside its missions, as large as in the game)
            p.about = Some(About { text: "".into(), pic: self.pic(Picture::Painting(format!("page:{}", c.id), emblem(c))) });
            p.aside.push(Item::new(self.id(&format!("teller:{}", c.id)), ""));
        }
        if let Some(m) = seen {
            let text = self.told_of(c, m, true);
            let world = c.missions.iter().any(|m| m.place.is_some());
            let pic = if world { Picture::Campaign(c.id.clone(), self.won_of(c)) } else { Picture::Mission(c.id.clone(), m.id.clone()) };
            p = p.with("story", Body::Story { title: self.cat(&m.title).into(), text: text.into(), pic: self.pic(pic) });
        }
        // (a lesson has nothing to choose or to read before it: it begins right here)
        let won = lessons && chosen.is_some_and(|m| self.world.progress.win(&c.id, &m.id).is_some());
        let (name, key) = match () {
            _ if won => ("play", "again"),
            _ if lessons => ("play", "play"),
            _ => ("briefing", "briefing-open"),
        };
        let on = self.main_for(name, key, Some(Sign::Flag), &chosen.map_or(String::new(), |m| self.cat(&m.title)));
        let mut act = vec![on];
        if self.is_drawn() {
            let beside = self.beside_campaign(c);
            if let Some(at) = beside.iter().position(|o| o.id == c.id) {
                let names = beside.iter().map(|c| self.campaign_title(c)).collect();
                p = p.with("tabs", Body::Pick(Pick { tabs: true, ..self.pick("campaign-of", "", names, at) }));
            }
            if c.difficulties.len() > 1 && !lessons {
                p = p.with("difficulty", Body::Pick(self.difficulty_pick(c)));
            }
            act.push(self.small("behind:campaign-rest", "presets-other", None));
        }
        p.with("act", Body::Items(Items::new("campaign-act", act)))
            .with("help", Body::Explain(2))
            .first(self.id(&first))
            .hint(Action::Confirm, &self.t(if name == "play" { "play" } else { "hint-choose" }))
            .hint(Action::Extra, &self.t(key))
    }

    fn difficulty_pick(&self, c: &Campaign) -> Pick {
        let at = c.difficulties.iter().position(|d| Some(*d) == self.at.campaign.difficulty).unwrap_or(0);
        let names = c.difficulties.iter().map(|d| self.cat(&d.text())).collect();
        self.pick("difficulty", "difficulty", names, at)
    }

    fn choose_difficulty(&mut self, n: usize) {
        self.at.campaign.difficulty = self.campaign_open().and_then(|c| c.difficulties.get(n).copied());
        // (in Settlers IV it holds for all campaigns)
        if self.is_page_of_four() && self.is_drawn() {
            self.at.level = self.at.campaign.difficulty;
        }
    }

    /// What is seldom needed beside the missions.
    pub(crate) fn campaign_rest_sheet(&self) -> Option<Page> {
        let c = self.campaign_open()?;
        let closed = self.open_missions(c).iter().any(|open| !open);
        let mut all = Vec::new();
        if closed {
            all.push(self.small("open-all", "open-all", None));
        }
        all.extend([self.small("keep-progress", "keep-progress", None), self.small("take-progress", "take-progress", None)]);
        let first = all[0].id;
        Some(Page::new("behind", "behind", &self.campaign_title(c)).with("act", self.small_items("campaign-rest", all)).first(first))
    }

    /// The mission that is chosen, and its number from 0.
    fn mission_open(&self) -> Option<(&Campaign, usize, &Mission)> {
        let c = self.campaign_open()?;
        let id = self.at.campaign.list.chosen.strip_prefix("mission:").unwrap_or("");
        let n = c.missions.iter().position(|m| m.id == id).unwrap_or(0);
        Some((c, n, c.missions.get(n)?))
    }

    /// What a mission says: what to do, what happened so far, and tips. Paragraphs have an empty line
    /// between them.
    fn told_of(&self, c: &Campaign, m: &Mission, tips: bool) -> String {
        let words = |t: &wusel_catalog::Text| plain(self.cat(t).trim());
        let mut all: Vec<String> = Vec::new();
        all.extend(m.task.as_ref().map(|t| format!("*{}*", words(t))));
        // (what a campaign says of itself may be nothing but the task of its first mission)
        let of_all = c.story.as_ref().filter(|s| !c.missions.iter().any(|m| m.task.as_ref().is_some_and(|t| words(t) == words(*s))));
        all.extend(m.story.as_ref().or(of_all).map(words));
        all.extend(m.tips.as_ref().filter(|_| tips).map(|t| format!("*{}*\n{}", self.t("mission-tips"), words(t))));
        all.retain(|t| !t.is_empty() && t != "**");
        all.join("\n\n")
    }

    /// Before a mission: its land with everybody's places, what to do, what happened so far, and how
    /// to play it.
    pub(crate) fn briefing(&self) -> Page {
        let Some((c, n, m)) = self.mission_open() else {
            return Page::new("briefing", "briefing", &self.t("briefing")).with("story", self.empty("campaigns-none", "campaigns-none-text"));
        };
        if self.is_page_of_four() {
            return self.briefing_of_four(c, m);
        }
        let people = m.tribe.as_ref().map_or(String::new(), |t| self.t(&format!("people-{t}")));
        let number = self.tw("briefing-number", &[("n", &(n + 1).to_string())]);
        let land = self.pic(Picture::Briefing(c.id.clone(), m.id.clone()));
        let story = Body::Story { title: self.t("briefing").into(), text: self.told_of(c, m, self.at.tips).into(), pic: None };
        let mut act = vec![self.main("play", "play", Some(Sign::Flag))];
        let films = self.films_of(c, m);
        act.extend(films.before.then(|| self.small("film", "mission-film", Some(Sign::Play))));
        act.extend(films.after.then(|| self.small("film-won", "mission-film-won", Some(Sign::Play))));
        let mut p = Page::new("briefing", "briefing", &self.cat(&m.title)).note(&Menu::line(&[&self.campaign_title(c), &number, &people]));
        if let Some(land) = land {
            p = p.with("main", Body::Own(Rc::new(move |_| whole(land))));
        }
        p = p.with("story", story).with("act", Body::Items(Items::new("briefing-act", act)));
        if c.difficulties.len() > 1 && !self.is_drawn() {
            p = p.with("difficulty", Body::Pick(self.difficulty_pick(c)));
        }
        let mut more = Vec::new();
        if m.speech.is_some() && self.world.can.speak {
            more.push(match self.world.speaking {
                true => self.small("listen", "briefing-hush", Some(Sign::Pause)),
                false => self.small("listen", "briefing-listen", Some(Sign::Play)),
            });
        }
        if m.tips.is_some() {
            let shown = if self.at.tips { "briefing-no-tips" } else { "mission-tips" };
            more.push(self.small("tips", shown, Some(Sign::Ask)));
        }
        // (not beside the button that begins: on the page before, the one that goes on stood there, and
        // whoever presses twice would be in a room for guests)
        if self.world.can.people > 1 || self.world.can.lan {
            more.push(self.small("together", "campaign-together", Some(Sign::Person)));
        }
        p = p.with("preset", Body::Pick(self.campaign_preset()));
        if !more.is_empty() {
            p = p.with("more", Body::Items(Items::new("briefing-more", more)));
        }
        p.first(self.id("play")).hint(Action::Extra, &self.t("play"))
    }

    /// In Settlers IV all a mission has to say is on this page and nowhere before it: its name and task, what happened, its land
    /// and the tips.
    fn briefing_of_four(&self, c: &Campaign, m: &Mission) -> Page {
        let words = |t: &wusel_catalog::Text| plain(self.cat(t).trim());
        let mut p = Page::new("briefing", "briefing", &self.campaign_title(c));
        // (its place is there before the picture is, and also for a mission without one)
        let land = self.pic(Picture::Briefing(c.id.clone(), m.id.clone()));
        p = p.with("main", Body::Own(Rc::new(move |_| land.map_or_else(node::space, whole))));
        let task = m.task.as_ref().map_or(String::new(), words);
        let of_all = c.story.as_ref().filter(|s| words(*s) != task);
        let story = m.story.as_ref().or(of_all).map_or(String::new(), words);
        p = p.with("task", Body::Story { title: self.cat(&m.title).into(), text: task.into(), pic: None });
        p = p.with("story", Body::Story { title: "".into(), text: story.into(), pic: None });
        if let Some(t) = m.tips.as_ref().filter(|_| !self.is_drawn() || self.at.tips) {
            p = p.with("tips", Body::Story { title: self.t("mission-tips").into(), text: words(t).into(), pic: None });
        }
        let films = self.films_of(c, m);
        let mut more = Vec::new();
        if m.speech.is_some() && self.world.can.speak {
            more.push(self.small("listen", if self.world.speaking { "briefing-hush" } else { "briefing-listen" }, None));
        }
        if m.tips.is_some() && self.is_drawn() {
            more.push(self.small("tips", if self.at.tips { "briefing-no-tips" } else { "mission-tips" }, None));
        }
        more.extend(films.before.then(|| self.small("film", "mission-film", None)));
        more.extend(films.after.then(|| self.small("film-won", "mission-film-won", None)));
        if self.world.can.people > 1 || self.world.can.lan {
            more.push(self.small("together", "campaign-together", None));
        }
        p = p.with("act", Body::Items(Items::new("briefing-act", vec![self.main("play", "play", Some(Sign::Flag))])));
        p = p.with("preset", Body::Pick(self.campaign_preset()));
        if !more.is_empty() {
            p = p.with("more", Body::Items(Items::new("briefing-more", more)));
        }
        p.first(self.id("play")).hint(Action::Extra, &self.t("play"))
    }

    /// The films of a mission that can be seen now: the one for whoever has won it is no secret after that.
    fn films_of(&self, c: &Campaign, m: &Mission) -> Films {
        Films { after: m.films.after && self.world.progress.win(&c.id, &m.id).is_some(), ..m.films }
    }

    /// Go to this mission, if it can be played. A lesson begins at once.
    fn open_briefing(&mut self, ui: &mut Ui, mission: &str) {
        let Some(c) = self.campaign_open() else { return };
        let Some(m) = c.mission(mission) else { return };
        if !self.is_open(c, mission) {
            return self.ask_open(ui, mission);
        }
        if m.path().is_none() {
            let (title, text) = (self.cat(&m.title), format!("{}\n\n{}", self.t("mission-no-file"), self.t("files-how")));
            let from = self.campaign_source(c);
            return self.no_files(ui, &title, text, &from);
        }
        let lesson = c.kind == Kind::Tutorial;
        self.at.campaign.list.chosen = format!("mission:{mission}");
        self.at.tips = false;
        if lesson {
            return self.play(ui, false);
        }
        self.open(ui, "briefing");
    }

    /// Somebody reads the briefing that is open aloud, if there is anybody.
    pub(crate) fn read_aloud(&mut self) {
        let Some((c, _, m)) = self.mission_open() else { return };
        if m.speech.is_some() && self.world.can.speak {
            let (campaign, mission) = (c.id.clone(), m.id.clone());
            self.out(Out::Speak(Some((campaign, mission))));
        }
    }

    pub(crate) fn on_briefing(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "preset") => {
                if let Some(n) = self.campaign_presets().get(*n).copied() {
                    self.choose_campaign_preset(n);
                }
            }
            (What::Choose(n), "difficulty") => self.choose_difficulty(*n),
            (What::Press, "play" | "together") => self.play(ui, name == "together"),
            (What::Press, "film" | "film-won") => {
                let Some((c, _, m)) = self.mission_open() else { return };
                let film = Out::Film { campaign: c.id.clone(), mission: m.id.clone(), won: name == "film-won" };
                if self.world.speaking {
                    self.out(Out::Speak(None));
                }
                self.out(film);
            }
            (What::Press, "tips") => self.at.tips = !self.at.tips,
            // (whoever does not want to hear one hears none of the others by itself)
            (What::Press, "listen") => {
                self.at.quiet = self.world.speaking;
                if self.world.speaking { self.out(Out::Speak(None)) } else { self.read_aloud() }
            }
            _ => {}
        }
    }

    pub(crate) fn on_campaigns(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "game") => {
                let (_, tags) = self.game_tabs("", |t| self.world.campaigns.iter().any(|c| c.source == t));
                self.at.campaigns.game = tags.get(*n).copied().unwrap_or("").into();
                self.at.shelf = None;
            }
            (What::Choose(n), "difficulty") => self.choose_difficulty(*n),
            (What::Choose(n), "campaign-of") => {
                let other = self.campaign_open().and_then(|c| self.beside_campaign(c).get(*n).map(|c| c.id.clone()));
                if let Some(id) = other {
                    self.open_campaign(ui, &id);
                }
            }
            (What::Press, "open-all") => {
                let Some(c) = self.campaign_open().map(|c| c.id.clone()) else { return };
                let q = self.question("open-all", "open-all-text", &["back", "open-all"]);
                let chosen = self.at.campaign.list.chosen.trim_start_matches("mission:").to_string();
                return self.over(ui, None, Place::Center, Over::Ask(q, Then::OpenAnyway(c, chosen)));
            }
            (What::Choose(n), "campaign-level") => self.at.level = Some([Difficulty::Easy, Difficulty::Normal][(*n).min(1)]),
            (What::Press, _) if name.starts_with("pack:") && self.is_page_of_four() => self.open_pack_of_four(ui, &name[5..]),
            (What::Choose(n), "packs") => {
                let name = self.packs_shown().get(*n).map(|p| p.name.clone());
                self.at.shelf = name;
            }
            (What::Choose(n), "preset") => {
                if let Some(n) = self.campaign_presets().get(*n).copied() {
                    self.choose_campaign_preset(n);
                }
            }
            (What::Press, "briefing" | "play") => {
                if let Some(id) = self.mission_open().map(|(_, _, m)| m.id.clone()) {
                    self.open_briefing(ui, &id);
                }
            }
            (What::Press, "keep-progress") => {
                let (name, text) = (self.t("progress-file"), self.world.progress.to_text());
                self.out(Out::SaveText { name, text });
            }
            (What::Press, "take-progress") => self.out(Out::ChooseFile(None)),
            (What::Press, _) if name.starts_with("campaign:") => {
                let Some(c) = self.campaign_named(name) else { return };
                if c.ready() {
                    let id = c.id.clone();
                    self.at.campaigns.chosen = name.into();
                    return self.open_campaign(ui, &id);
                }
                let text = format!("{}\n\n{}", self.campaign_missing(c), self.t("files-how"));
                let from = self.campaign_source(c);
                self.no_files(ui, &self.campaign_title(c), text, &from);
            }
            // (in our own menus the first press shows what it is about; on a map of the world that stands there already)
            (What::Press, _) if name.starts_with("mission:") && self.is_drawn() && self.only_shows(name) => {}
            (What::Press, _) if name.starts_with("mission:") => self.open_briefing(ui, &name["mission:".len()..]),
            _ => {}
        }
    }

    /// Another mission of the list is chosen now.
    fn only_shows(&mut self, name: &str) -> bool {
        let Some(c) = self.campaign_open().filter(|c| c.missions.iter().all(|m| m.place.is_none())) else { return false };
        let items = self.mission_items(c);
        !self.choose_row("campaign", &items, name)
    }

    /// Where its files are to be had: the page of a campaign made by players,
    /// else its game.
    fn campaign_source(&self, c: &Campaign) -> String {
        let from = c.id.strip_prefix("library:").filter(|id| self.world.sources.iter().any(|s| s.id == *id));
        from.unwrap_or(&c.source).into()
    }

    /// Something needs files that are not there. `from`: the game (`s2`) or
    /// source that has them.
    pub(crate) fn no_files(&mut self, ui: &mut Ui, title: &str, text: String, from: &str) {
        let q = crate::menu::Question { title: title.into(), text, ..self.question("", "", &["ok", "files-here"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Source(from.into())));
    }

    fn play(&mut self, ui: &mut Ui, together: bool) {
        let Some((c, _, m)) = self.mission_open() else { return };
        let (campaign, mission, difficulty, name) = (c.id.clone(), m.id.clone(), self.at.campaign.difficulty, self.cat(&m.title));
        if self.world.speaking {
            self.out(Out::Speak(None));
        }
        // whoever waits in our room comes along
        if together || self.world.host() && self.others() {
            self.wait_for_map(&name);
            self.out(Out::OpenMission { campaign, mission, difficulty });
            return self.open(ui, "free");
        }
        self.out_alone(ui, Out::Mission { campaign, mission, difficulty });
    }
}
