// SPDX-License-Identifier: GPL-3.0-or-later

//! What lies over a page: short lists, one place of a match, answers.

use super::named;
use crate::{
    menu::{EXPERIMENTS, FOREIGN, Menu, PICTURES, Question, Then},
    out::{Out, SetupStep},
    words::plain,
    world::*,
};
use std::rc::Rc;
use wusel_formats::gfx::PLAYER_COLORS;
use wusel_match::{
    GameId, Handicap,
    ai::{self, Cheat, Computer, Temper},
    setup::{DARK_TRIBE, Setup, Tribe, Wish},
};
use wusel_ui::{
    node::{Sign, id},
    page::*,
    ui::{Event, Ui, What},
};

/// `tribe:3` → `tribe`, 3.
fn parts(cell: &str) -> Option<(&str, u8)> {
    let (what, n) = cell.split_once(':')?;
    Some((what, n.parse().ok()?))
}

/// A line in the list of tribes: whose economy and rules (`None`: by chance), and whose pictures
/// if they are another one's.
#[derive(Clone, Copy, PartialEq)]
struct Played {
    tribe: Option<Tribe>,
    guise: Option<Tribe>,
}

/// The parts of a list of tribes, in the order they stand in: by whose rules they play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kin {
    Chance,
    /// Those of the match's own game.
    Home,
    /// Guests that bring their own rules.
    Guests,
    /// Tribes of another game by the rules of the map.
    Adopted,
    /// Guests that play by other rules than at home and than the map's.
    Strange,
    /// Only the pictures are other ones.
    Pictures,
}

impl Played {
    fn kin(&self, s: &Setup) -> Kin {
        match self.tribe {
            _ if self.guise.is_some() => Kin::Pictures,
            None => Kin::Chance,
            Some(t) => match (t.game == s.rules(), t.is_adopted()) {
                (true, false) => Kin::Home,
                (false, false) => Kin::Guests,
                (true, true) => Kin::Adopted,
                (false, true) => Kin::Strange,
            },
        }
    }
}

/// A tribe that works but is still being tried out in this match: it has a flask wherever it stands.
pub(super) fn on_trial(s: &Setup, t: Tribe) -> bool {
    is_on_trial(t.home().game) || is_hidden(s, t)
}

/// Offered only with "Show experimental things".
fn is_hidden(s: &Setup, t: Tribe) -> bool {
    t.is_adopted() || t == DARK_TRIBE || t.game == GameId::S2 && s.rules() != GameId::S2
}

impl Menu {
    /// Tribes for a place: chance, those that play there, and those of another game that only lend
    /// their pictures. Of the one that is chosen now there is a line for every economy it can have.
    /// Whoever has not asked for the peoples of the other games is offered those of the map's, and
    /// what is still being tried out only whoever asked for that. What somebody has stays in the list.
    fn tribe_choices(&self, s: &Setup, n: u8) -> Vec<Played> {
        let Some(p) = s.place(n) else { return Vec::new() };
        let chance = (!p.fixed).then_some(None).into_iter();
        let alone = !self.with_foreign();
        let trials = self.experiments();
        let own = |t: &Tribe| match t {
            _ if Some(*t) == p.tribe => true,
            _ if !trials && is_hidden(s, *t) => false,
            _ => !alone || t.game == s.rules() && !t.is_adopted(),
        };
        let tribes = s.all_tribes(n).into_iter().filter(|t| (!p.fixed || Some(*t) == p.tribe) && own(t)).map(Some);
        let mut all: Vec<Played> = chance.chain(tribes).map(|tribe| Played { tribe, guise: None }).collect();
        for (guise, usual) in s.guises(n).into_iter().filter(|g| !alone && trials || p.guise == Some(g.0)) {
            let variants = if p.guise == Some(guise) { s.variants(n, guise) } else { vec![usual] };
            let variants = variants.into_iter().filter(|v| !p.fixed || Some(*v) == p.tribe);
            all.extend(variants.map(|v| Played { tribe: Some(v), guise: Some(guise) }));
        }
        all.sort_by_key(|x| (x.kin(s), x.tribe.is_some_and(|t| is_hidden(s, t))));
        all
    }

    /// Whether the tribes that only have other pictures stand in the list of this place: once somebody
    /// has unfolded them, or if one of them plays there.
    fn shows_pictures(&self, s: &Setup, n: u8) -> bool {
        self.at.free.pictures.get(&n).copied().unwrap_or_else(|| s.place(n).is_some_and(|p| p.guise.is_some()))
    }

    /// They are unfolded or folded again.
    pub(crate) fn fold_pictures(&mut self, n: u8) {
        let Some(open) = self.world.setup.as_ref().map(|s| self.shows_pictures(s, n)) else { return };
        self.at.free.pictures.insert(n, !open);
    }

    /// There are tribes or pictures for this place that only whoever asks for experimental things sees.
    fn hides_trials(&self, s: &Setup, n: u8) -> bool {
        let there = || s.all_tribes(n).iter().any(|t| is_hidden(s, *t)) || !s.guises(n).is_empty();
        !self.experiments() && self.with_foreign() && s.place(n).is_some_and(|p| !p.fixed) && there()
    }

    /// Somebody has asked for the peoples of all games: in a room that is for the host to say.
    fn with_foreign(&self) -> bool {
        match &self.world.setup {
            Some(s) if !self.world.host() => s.options.iter().any(|o| o.0 == "guests" && o.1 != 0),
            _ => self.switched("guests").unwrap_or(self.world.only.is_none()),
        }
    }

    /// Computer players that only play tribes of other games are there with those, or if one of them
    /// plays already.
    pub(super) fn computers_here(&self, s: &Setup, n: u8) -> Vec<Computer> {
        let mut all = s.computers(n);
        if self.with_foreign() || s.place(n).is_some_and(|p| p.fixed) {
            return all;
        }
        let now = s.place(n).and_then(|p| p.computer.as_ref());
        let at_home = |c: &Computer| ai::find(c).is_some_and(|a| a.about().tribes.iter().any(|t| t.game == s.rules()));
        if all.iter().any(at_home) {
            all.retain(|c| at_home(c) || now.is_some_and(|x| x.ai == c.ai));
        }
        all
    }

    /// The line below the tribes at home, where there are more with those of the other games: a switch,
    /// the same as on the page with the games.
    fn foreign_line(&self, s: &Setup, n: u8) -> Option<Item> {
        let trials = self.experiments();
        let more = || s.all_tribes(n).iter().any(|t| t.game != s.rules() && (trials || !is_hidden(s, *t)));
        let there = self.world.host() && self.guests().is_some() && s.place(n).is_some_and(|p| !p.fixed) && more();
        let on = self.with_foreign();
        there.then(|| Item {
            rank: Rank::Small,
            note: self.t(if on { "on" } else { "off" }).into(),
            sign: on.then_some(Sign::Check),
            ..Item::new(self.id(FOREIGN), &self.t("guests"))
        })
    }

    /// There is something to choose in the list of tribes.
    pub(crate) fn can_choose_tribe(&self, s: &Setup, n: u8) -> bool {
        s.place(n).is_some_and(|p| !p.fixed) || self.tribe_choices(s, n).len() > 1
    }

    fn team_choices(s: &Setup) -> Vec<u8> {
        // as many as there are places, but nobody wants to look through a hundred: the numbers in use and some more
        let most = s.places.iter().map(|p| p.team).max().unwrap_or(0).saturating_add(2).max(8);
        (0..=(s.places.len() as u8).min(most)).collect()
    }

    fn tribe_items(&self, s: &Setup, n: u8, name: &str) -> Items {
        let now = s.place(n).map(|p| Played { tribe: p.tribe, guise: p.guise });
        let all = self.tribe_choices(s, n);
        let make = |i: usize, p: &Played| {
            let item = Item { rank: Rank::Small, ..Item::new(self.id(&format!("{name}:{i}")), "") };
            match &p.guise.or(p.tribe) {
                None => Item { sign: Some(Sign::Dice), ..named(item, &self.t("by-chance")) },
                Some(shown) => {
                    // (called after who really plays, whatever it looks like)
                    let t = p.tribe.unwrap_or(*shown);
                    let game = self.t(&format!("game-{}", tag(t.game)));
                    let (note, help) = match p.kin(s) {
                        Kin::Pictures => (self.tw("looks-like", &[("name", &self.tribe_name(*shown))]), self.t("guise-help")),
                        // (the heading says whose rules)
                        Kin::Guests => (String::new(), self.tw("tribe-guest-help", &[("game", &game)])),
                        Kin::Adopted | Kin::Strange => (String::new(), self.tw("tribe-adopted-help", &[("game", &game)])),
                        _ if on_trial(s, t) => (self.t("experimental"), String::new()),
                        _ => (String::new(), String::new()),
                    };
                    // (nobody shall take for finished what is still being tried out)
                    let trial = p.guise.is_some() || on_trial(s, t);
                    let help = if trial && !help.is_empty() { format!("{help} ({})", self.t("experimental")) } else { help };
                    let item = Item { note: note.into(), help: help.into(), sign: trial.then_some(Sign::Trial), ..item };
                    let item = Item { badge: badge(tag(t.home().game)).into(), pic: self.pic(Picture::Tribe(*shown)), ..named(item, &self.tribe_name(t)) };
                    if self.world.installed(tag(shown.game)) { item } else { Menu::lock(Item { note: self.t("files-missing").into(), ..item }) }
                }
            }
        };
        // each game has a heading of its own; where only one kind of them is there, nobody has to be told which
        let kind = |p: &Played| (p.kin(s), p.tribe.filter(|_| p.guise.is_none()).map(|t| t.game));
        let kinds = all.iter().map(kind).filter(|k| k.0 != Kin::Chance).collect::<Vec<_>>();
        let several = kinds.first() != kinds.last();
        let open = self.shows_pictures(s, n);
        let (mut items, mut heads, mut chosen, mut last): (Vec<Item>, Vec<(usize, Rc<str>)>, _, _) = (Vec::new(), Vec::new(), None, (Kin::Chance, None));
        let mut switch = self.foreign_line(s, n);
        for (i, p) in all.iter().enumerate() {
            let kin = p.kin(s);
            if kin > Kin::Home {
                items.extend(switch.take());
            }
            if kind(p) != last {
                last = kind(p);
                let short = p.tribe.map_or("", |t| badge(tag(t.game)));
                let game = p.tribe.map_or(String::new(), |t| self.t(&format!("game-{}", tag(t.game))));
                let head = match kin {
                    Kin::Chance | Kin::Pictures => String::new(),
                    Kin::Home => game,
                    Kin::Guests => self.tw("tribes-guests", &[("game", &game)]),
                    Kin::Adopted => self.tw("tribes-adopted", &[("short", short)]),
                    Kin::Strange => self.tw("tribes-strange", &[("short", short)]),
                };
                if several && !head.is_empty() {
                    heads.push((items.len(), head.into()));
                }
                if kin == Kin::Pictures {
                    // its line is its heading: it folds and unfolds them
                    let sign = Some(if open { Sign::Up } else { Sign::Down });
                    items.push(Item { rank: Rank::Small, sign, help: self.t("tribes-pictures-help").into(), ..Item::new(self.id(PICTURES), &self.t("tribes-pictures")) });
                }
            }
            if kin == Kin::Pictures && !open {
                continue;
            }
            if Some(*p) == now {
                chosen = Some(items.len());
            }
            items.push(make(i, p));
        }
        items.extend(switch);
        Items { chosen, heads: heads.into(), ..Items::new(name, items) }
    }

    /// "Red"; from the twenty-first on they only have a number.
    pub(crate) fn color_name(&self, color: u8) -> String {
        if usize::from(color) < PLAYER_COLORS.len() {
            return self.t(&format!("color-{color}"));
        }
        self.tw("color-number", &[("n", &(u32::from(color) + 1).to_string())])
    }

    fn color_items(&self, s: &Setup, n: u8, name: &str) -> Items {
        let make = |c: u8| {
            // a colour somebody plays with stays theirs
            let theirs = (1..=s.places.len() as u8).any(|o| o != n && s.places[o as usize - 1].color == c && s.at(o).next().is_some());
            let item = Item { rank: Rank::Small, pic: Some(id(&format!("color:{c}"))), ..Item::new(self.id(&format!("{name}:{c}")), &self.color_name(c)) };
            if theirs { Item { locked: true, help: self.t("color-taken").into(), ..item } } else { item }
        };
        Items { chosen: s.place(n).map(|p| p.color as usize), ..Items::new(name, (0..s.colors()).map(make).collect()) }
    }

    /// A short list next to a cell.
    pub(crate) fn choose(&self, cell: &str, _seat: usize) -> Option<Page> {
        if let Some(page) = self.goal_sheet(cell) {
            return Some(page);
        }
        let of_people = |o: &&Opt| cell.strip_prefix("opt:") == Some(&o.key) && !o.peoples.is_empty();
        if let Some(o) = self.world.options.iter().find(of_people) {
            let items = self.people_items(o);
            let first = items.chosen.and_then(|c| items.items.get(c)).map(|i| i.id).unwrap_or_default();
            return Some(Page::new("choose", "choose", &self.option_name(o)).with("main", Body::Items(items)).first(first));
        }
        if let Some((title, items)) = self.names_behind(cell) {
            let first = items.chosen.and_then(|c| items.items.get(c)).map_or(items.items[0].id, |i| i.id);
            return Some(Page::new("choose", "choose", &title).with("main", Body::Items(items)).first(first));
        }
        let s = self.world.setup.as_ref()?;
        let (what, n) = parts(cell)?;
        s.place(n)?;
        let (title, items) = match what {
            "tribe" => {
                let mut items = self.tribe_items(s, n, "choice");
                // (there would be more of them)
                // (with the tribes of other games: without them the list is as short as it can be)
                if (self.with_foreign() || self.guests().is_none()) && (self.hides_tribes(s) || self.hides_trials(s, n)) {
                    let more = Item { rank: Rank::Small, sign: Some(Sign::Trial), ..Item::new(self.id(EXPERIMENTS), &self.t("experimental-hidden")) };
                    items.items = items.items.iter().cloned().chain([more]).collect();
                }
                ("col-tribe", items)
            }
            "color" => ("col-color", self.color_items(s, n, "choice")),
            "team" => {
                let now = s.place(n)?.team;
                let teams = Menu::team_choices(s);
                let make = |t: &u8| Item { rank: Rank::Small, ..Item::new(self.id(&format!("choice:{t}")), &self.team_name(*t)) };
                let items = teams.iter().map(make).collect();
                ("col-team", Items { chosen: teams.iter().position(|t| *t == now), ..Items::new("choice", items) })
            }
            _ => return None,
        };
        let first = items.chosen.and_then(|c| items.items.get(c)).map(|i| i.id).unwrap_or_default();
        Some(Page::new("choose", "choose", &self.t(title)).with("main", Body::Items(items)).first(first))
    }

    /// What opens behind the name of a control with arrows, and the groups for presets.
    fn names_behind(&self, cell: &str) -> Option<(String, Items)> {
        if cell == "preset-group" {
            return Some((self.t("presets-group"), self.group_items()));
        }
        if cell == "preset-other" {
            return Some((self.t("presets-other"), self.other_items()));
        }
        if cell == "numbers-other" {
            return Some((self.t("presets-other"), self.number_act_items()));
        }
        if cell == "filter:balance" {
            return Some((self.t("numbers-balance"), self.balance_items()?));
        }
        if cell == "show-door" {
            return Some((self.t("watch-together"), self.show_doors()));
        }
        let own = cell.starts_with("balance:") || ["filter:group", "filter:show", "category", "group", "tribe", "compare:peoples"].contains(&cell);
        let page = match self.list_on(cell) {
            Some(p) => p,
            None if !own => return None,
            None if cell == "filter:group" && self.page() == "presets" => self.filter_sheet(),
            None => self.shown(),
        };
        let (title, names, at) = page.parts.iter().find_map(|p| match &p.body {
            Body::Pick(k) if k.id == id(cell) => Some((k.name.clone(), k.names.clone(), k.at)),
            Body::Options(all) => all.iter().find(|e| e.id == id(cell)).and_then(|e| match &e.value {
                Value::Choice { names, at } => Some((e.name.clone(), names.clone(), *at)),
                _ => None,
            }),
            _ => None,
        })?;
        let item = |(n, name): (usize, &std::rc::Rc<str>)| Item { rank: Rank::Small, ..Item::new(self.id(&format!("choice:{n}")), name) };
        let mut items: Vec<Item> = names.iter().enumerate().map(item).collect();
        if cell == "balance:picture" {
            items.iter_mut().zip(self.face_pictures()).for_each(|(i, pic)| i.pic = pic);
        }
        Some((title.to_string(), Items { chosen: Some(at), ..Items::new("choice", items) }))
    }

    /// The page on which the name of this choice opens a list of all ([`Page::lists`]).
    fn list_on(&self, cell: &str) -> Option<Page> {
        self.below_lists().find(|p| p.lists.contains(&id(cell)))
    }

    pub(crate) fn chosen(&mut self, ui: &mut Ui, cell: &str, seat: usize, choice: usize) {
        if let Some(p) = self.list_on(cell) {
            // as if somebody had gone there with the arrows
            return self.event(ui, &Event { seat, page: p.id, id: id(cell), index: 0, what: What::Choose(choice) });
        }
        match cell {
            "preset-group" => return self.group_chosen(ui, choice),
            "preset-other" => return self.other_chosen(ui, seat, choice),
            "numbers-other" => return self.number_act_chosen(ui, seat, choice),
            "show-door" => return self.show_door_chosen(ui, choice),
            // as if somebody had gone there with the arrows (on the page itself it need not stand)
            "filter:group" | "filter:balance" | "filter:show" | "category" | "group" | "tribe" | "compare:peoples" | "opt:goal" | "wl-goal" => {
                let e = Event { seat, page: id(self.page()), id: self.id(cell), index: 0, what: What::Choose(choice) };
                return self.event(ui, &e);
            }
            _ if cell.starts_with("balance:") => {
                let e = Event { seat, page: id(self.page()), id: self.id(cell), index: 0, what: What::Choose(choice) };
                return self.event(ui, &e);
            }
            _ => {}
        }
        if let Some(key) = cell.strip_prefix("opt:") {
            let people = self.world.options.iter().find(|o| o.key == key).and_then(|o| o.peoples.get(choice).copied().flatten());
            return match people.filter(|t| !self.world.installed(tag(t.game))) {
                Some(t) => self.lacks(ui, t),
                None => self.set_option(ui, key, choice as i32),
            };
        }
        let Some((what, n)) = parts(cell) else { return };
        match what {
            "tribe" => self.set_tribe(ui, n, choice),
            "team" => self.set_team(n, choice as u8),
            "color" => self.set_color(n, choice as u8),
            _ => {}
        }
    }

    fn set_team(&mut self, n: u8, team: u8) {
        match self.world.setup.as_ref().and_then(|s| self.own_at(s, n)) {
            Some(local) => self.wish(Wish::Team { local, team }),
            None => self.change(|s| {
                if let Some(p) = s.place_mut(n) {
                    p.team = team;
                }
            }),
        }
    }

    fn set_color(&mut self, n: u8, color: u8) {
        match self.world.setup.as_ref().and_then(|s| self.own_at(s, n)) {
            Some(local) => self.wish(Wish::Color { local, color }),
            None => self.change(|s| _ = s.set_color(n, color)),
        }
    }

    /// The files of a tribe's game are missing.
    fn lacks(&mut self, ui: &mut Ui, t: Tribe) {
        let text = format!("{}\n\n{}", self.tw("campaign-no-game", &[("game", &self.t(&format!("game-{}", tag(t.game))))]), self.t("files-how"));
        self.no_files(ui, &self.tribe_name(t), text, tag(t.game));
    }

    fn set_tribe(&mut self, ui: &mut Ui, n: u8, choice: usize) {
        let Some(s) = &self.world.setup else { return };
        let Some(Played { tribe, guise }) = self.tribe_choices(s, n).get(choice).copied() else { return };
        if let Some(t) = guise.or(tribe).filter(|t| !self.world.installed(tag(t.game))) {
            return self.lacks(ui, t);
        }
        match self.own_at(s, n) {
            Some(local) => self.wish(Wish::Guise { local, tribe, guise }),
            None => self.change(|s| _ = s.give_guise(n, tribe, guise)),
        }
    }

    // ---- one place ----

    /// Everything about one place of the match: who plays here and how.
    pub(crate) fn place_sheet(&self, n: u8) -> Option<Page> {
        let s = self.world.setup.as_ref()?;
        let p = s.place(n)?;
        let (host, own) = (self.world.host(), self.own_at(s, n));
        let people = s.at(n).next().is_some();
        let mut main = Vec::new();
        let mut chosen = None;
        let free = !p.closed && p.computer.is_none() && (s.shared || !people);
        if own.is_none() && (free || host) && !s.campaign {
            main.push(self.small("sit", "place-sit", Some(Sign::Person)));
        }
        if own.is_some() && self.world.together() {
            main.push(self.small("watch", "place-watch", None));
        }
        if host && own.is_none() {
            let (lines, there) = self.computer_lines("ai", &self.computers_here(s, n), p.computer.as_ref());
            chosen = there.map(|c| main.len() + c);
            main.extend(lines);
            if !people {
                if p.computer.is_none() {
                    chosen = Some(main.len() + p.closed as usize);
                }
                main.push(self.small("nobody", "place-nobody", None));
                main.push(self.small("closed", "place-close", Some(Sign::Lock)));
            }
        }
        let first = chosen.map(|c| main[c].id).unwrap_or_default();
        let title = self.tw("place", &[("n", &n.to_string())]);
        let mut page = Page::new("seat", "seat", &title);
        if !main.is_empty() {
            page = page.with("main", Body::Items(Items { chosen, ..Items::new("seat-who", main) }));
        }
        if let Some(c) = &p.computer {
            if host && !s.campaign && ai::find(c).is_some_and(|a| a.has_tempers()) {
                let at = Temper::ALL.iter().position(|t| *t == p.temper).unwrap_or_default();
                page = page.with("temper", Body::Pick(self.pick("temper", "temper", self.temper_names(), at)));
            }
            page = page.with("story", self.computer_story(c, s.handicap(n)));
        } else if !s.handicap(n).is_none() {
            let names: Vec<&str> = s.at(n).map(|p| p.name.as_str()).collect();
            page = page.with("story", Body::Story { title: names.join(" + ").into(), text: self.handicap_text(s.handicap(n)).into(), pic: None });
        }
        if let Some(body) = self.handicap_options(s, n) {
            page = page.with("handicap", body);
        }
        if let (Some(c), true) = (&p.computer, host)
            && let Some(ai) = ai::find(c)
        {
            let about = ai.about();
            let always = about.cheats_at(c.level);
            let choice = |x: &&Cheat| !always.contains(x);
            let switch = |x: &Cheat| {
                let (name, help) = self.cheat_switch(*x);
                Entry::new(self.id(&format!("cheat:{}", x.name())), &name, &help, Value::Switch(c.cheats.contains(x)))
            };
            let entries: Vec<Entry> = about.choices.iter().filter(choice).map(switch).collect();
            if !entries.is_empty() {
                page = page.with("cheats", Body::Options(entries.into()));
            }
            // (the usual one has a line for each of its levels)
            let levels = &about.levels;
            if levels.len() > 1 && s.computers(n).first().is_none_or(|usual| usual.ai != c.ai) {
                let names = levels.iter().map(|l| self.level_name(l)).collect();
                page = page.with("level", Body::Pick(self.pick("level", "level", names, usize::from(c.level).saturating_sub(1))));
            }
            if self.can_choose_tribe(s, n) {
                page = page.with("tribe", Body::Items(self.tribe_items(s, n, "its-tribe")));
            }
        }
        if own.is_some() || (host && p.computer.is_some()) {
            page = page.with("color", Body::Items(self.color_items(s, n, "its-color")));
            // the table has no room for the teams on every screen
            if !s.campaign {
                let names = Menu::team_choices(s).into_iter().map(|t| self.team_name(t)).collect();
                page = page.with("team", Body::Pick(self.pick("its-team", "col-team", names, p.team.into())));
            }
        }
        if host && own.is_none() && !s.campaign && self.world.can.minds {
            page = page.with("more", self.small_items("seat-more", vec![self.small("minds", "minds-own", Some(Sign::Plus))]));
        }
        Some(page.with("help", Body::Explain(2)).first(first))
    }

    pub(crate) fn temper_names(&self) -> Vec<String> {
        Temper::ALL.iter().map(|t| self.t(&format!("temper-{}", t.name()))).collect()
    }

    /// Name and help of the switch that lets a computer player do this.
    pub(crate) fn cheat_switch(&self, x: Cheat) -> (String, String) {
        let name = self.t(&format!("cheat-{}", x.name()));
        if x.is_bonus() { (format!("{} {name}", self.t("bonus-so")), self.t("bonus-help")) } else { (name, self.t("cheat-help")) }
    }

    pub(crate) fn ai_text(&self, a: &ai::About) -> String {
        self.known(&format!("ai-{}-text", a.id), &[]).unwrap_or_else(|| a.text.clone())
    }

    /// Who the computer player of a place is and how it cheats: from the place
    /// itself, guests may not have that one.
    fn computer_story(&self, c: &Computer, handicap: Handicap) -> Body {
        let known = ai::find(c);
        let about = known.as_ref().map(|a| a.about());
        let mut text = Vec::new();
        if let Some(a) = about {
            if !a.author.is_empty() {
                text.push(plain(&self.tw("by", &[("name", &a.author)])));
            }
            text.push(plain(&self.ai_text(a)));
        }
        if known.as_ref().is_some_and(|a| !a.has_tempers()) {
            text.push(self.t("temper-own"));
        }
        text.push(self.cheat_text(&c.cheats, c.head()));
        text.push(self.handicap_text(handicap));
        text.retain(|t| !t.is_empty());
        Body::Story { title: self.computer_name(c).into(), text: text.join("\n\n").into(), pic: None }
    }

    /// True: that was all, the sheet can go.
    pub(crate) fn on_place(&mut self, n: u8, e: &Event, name: &str) -> bool {
        if self.on_handicap(n, &e.what, name) {
            return false;
        }
        let Some(s) = &self.world.setup else { return true };
        let own = self.own_at(s, n);
        match (&e.what, name) {
            (What::Choose(l), "level") => {
                if let Some(old) = s.place(n).and_then(|p| p.computer.clone()) {
                    let mut new = Computer::new(&old.ai, *l as u8 + 1);
                    // what people allowed it stays allowed
                    let before = ai::find(&old).map(|a| a.about().cheats_at(old.level)).unwrap_or_default();
                    old.cheats.iter().filter(|c| !before.contains(c)).for_each(|c| _ = new.set_cheat(*c, true));
                    self.set_by_hand(n, Some(new));
                }
                return false;
            }
            (What::Choose(t), "temper") => {
                let temper = Temper::ALL.get(*t).copied().unwrap_or_default();
                self.change(|s| _ = s.set_temper(n, temper));
                return false;
            }
            (What::Choose(t), "its-team") => {
                self.set_team(n, *t as u8);
                return false;
            }
            (What::Switch(on), _) => {
                if let Some(cheat) = name.strip_prefix("cheat:").and_then(Cheat::from_name)
                    && let Some(mut c) = s.place(n).and_then(|p| p.computer.clone())
                    && c.set_cheat(cheat, *on)
                {
                    self.set_by_hand(n, Some(c));
                }
                return false;
            }
            (What::Press, "sit") => {
                // whoever pressed sits down here
                let local = if self.world.people.iter().any(|p| p.seat == e.seat) { e.seat as u8 } else { 0 };
                let sit = Wish::Sit { local, place: Some(n) };
                if !self.world.host() {
                    self.wish(sit);
                    return true;
                }
                self.at.free.by_hand.remove(&n);
                self.change(|s| {
                    s.set_closed(n, false);
                    s.set_computer(n, None);
                    s.apply(0, sit);
                });
            }
            (What::Press, "watch") => {
                if let Some(local) = own {
                    self.wish(Wish::Sit { local, place: None });
                }
            }
            (What::Press, "nobody") => self.set_by_hand(n, None),
            (What::Press, "closed") => {
                self.at.free.by_hand.insert(n);
                self.change(|s| s.set_closed(n, true));
            }
            (What::Press, PICTURES) => {
                self.fold_pictures(n);
                return false;
            }
            (What::Press, _) => {
                if name == "others" {
                    self.at.free.others ^= true;
                } else if let Some(line) = name.strip_prefix("ai:") {
                    let (ai, level) = super::computers::behind(line);
                    let levels = s.computers(n).iter().filter(|c| c.ai == ai).count();
                    let old = s.place(n).and_then(|p| p.computer.as_ref()).map(|c| c.level).filter(|l| usize::from(*l) <= levels);
                    let level = level.or(old).unwrap_or(levels.div_ceil(2) as u8);
                    let new = Computer::new(ai, level);
                    self.set_by_hand(n, Some(new));
                } else if let Some(c) = name.strip_prefix("its-color:").and_then(|c| c.parse().ok()) {
                    self.set_color(n, c);
                } else if let Some(t) = name.strip_prefix("its-tribe:").and_then(|t| t.parse::<usize>().ok()) {
                    let Some(Played { tribe, guise }) = self.tribe_choices(s, n).get(t).copied() else { return false };
                    if guise.or(tribe).is_none_or(|t| self.world.installed(tag(t.game))) {
                        self.change(|s| _ = s.give_guise(n, tribe, guise));
                    }
                }
                return false;
            }
            _ => return false,
        }
        true
    }

    // ---- answers ----

    fn leave_room(&mut self) {
        self.out(Out::Door(Door::Here));
        (self.world.lobby, self.world.machine, self.world.setup) = (Lobby::default(), 0, None);
        self.forget_map();
    }

    /// Leave the room or close it, if people say so, and then do `all`.
    pub(crate) fn ask_apart(&mut self, ui: &mut Ui, all: Vec<Out>) {
        let q = match self.world.host() {
            true => self.question("ask-close", "ask-close-text", &["no", "ask-close-yes"]),
            false => self.question("ask-leave", "ask-leave-text", &["no", "ask-leave-yes"]),
        };
        self.over(ui, None, wusel_ui::ui::Place::Center, crate::menu::Over::Ask(q, Then::Apart(all)));
    }

    /// Something that those in the room cannot take part in.
    pub(crate) fn out_alone(&mut self, ui: &mut Ui, out: Out) {
        if self.world.together() && self.others() { self.ask_apart(ui, vec![out]) } else { self.out(out) }
    }

    pub(crate) fn answered(&mut self, ui: &mut Ui, q: Question, then: Then, answer: usize) {
        let text = q.input.map(|i| i.0).unwrap_or_default();
        if then == Then::Client {
            return self.out(Out::Answer { id: q.id, answer, text });
        }
        if then == Then::Ended {
            return match answer {
                1 => self.open(ui, "result"),
                2 if self.world.to_replay => self.out(Out::ToReplay),
                n => self.out(Out::Ended { leave: n > 1 }),
            };
        }
        if then == Then::Cheats {
            return self.out(Out::Cheats(answer > 0));
        }
        if then == Then::Away {
            return self.out(Out::Away([Away::Stay, Away::Leave, Away::Save][answer.min(2)]));
        }
        if then == Then::Read {
            return self.news_seen();
        }
        if answer == 0 {
            return;
        }
        let typed = text.trim().to_string();
        match then {
            Then::Client | Then::Nothing | Then::Ended | Then::Away | Then::Cheats | Then::Read => {}
            Then::Do(all) => all.into_iter().for_each(|o| self.out(o)),
            Then::Source(id) => self.show_source(ui, &id),
            Then::Update => self.take_update(ui),
            Then::Tried => self.out(if answer == 1 { Out::Quit } else { Out::Install }),
            Then::Offer => self.offer_answered(ui, answer),
            Then::Experiments => self.show_experiments(ui),
            Then::OpenAnyway(campaign, mission) => self.open_anyway(ui, &campaign, &mission, answer == 1),
            Then::Remove => self.out(Out::Installing(SetupStep::Remove { all: answer == 1 })),
            Then::Leave => {
                self.at.leaving = true;
                if answer > 1 {
                    self.leave_room();
                }
                self.back(ui);
            }
            Then::Apart(all) => {
                self.leave_room();
                all.into_iter().for_each(|o| self.out(o));
                self.refresh(ui);
            }
            Then::Rename(..) if typed.is_empty() => {}
            Then::Rename("save", id) => self.out(Out::RenameSave { id, name: typed }),
            Then::Rename("replay", id) => self.out(Out::RenameReplay { id, name: typed }),
            Then::Rename("plan", id) => self.rename_plan(&id, &typed),
            Then::Rename("start", id) => self.rename_start(&id, &typed),
            Then::Rename(_, id) => self.rename_preset(&id, &typed),
            Then::ShowPreset(id) => self.show_presets(ui, &id),
            Then::TakePresets(all, group) => self.take_presets(ui, all, &group),
            Then::Group(_) if typed.is_empty() => {}
            Then::Group(old) => self.group_named(&old, &typed),
            Then::TakeRecipe(r) => self.recipe(r),
            Then::NamePlan => self.save_plan(ui, &typed),
            Then::DropPlan(id) => self.drop_plan(&id),
            Then::NameStart => self.keep_start(ui, &typed),
            Then::StartAgain(id) => self.start_again(&id),
            Then::DropStart(id) => self.drop_start(&id),
            Then::TakePlan(p) => self.add_plan(ui, *p),
            Then::TakeMind(m, row) => {
                self.out(Out::TakeMind(m));
                self.at.minds.chosen = row;
                self.open(ui, "minds");
            }
            Then::Option(key) => self.reset_option(&key),
            Then::Control(id) if answer == 1 => self.out(Out::ResetKey(id)),
            Then::Control(id) => self.out(Out::Unbind { id, pad: self.at.controls.pad }),
            Then::Folder(tag) => self.out(Out::Folder { tag, folder: typed }),
            Then::ResetNumbers => self.reset_numbers(ui, None),
            Then::Balance(what) => self.balance_told(what, &typed),
            Then::Account if typed.is_empty() => {}
            Then::Account if answer == 1 => self.out(Out::NewAccount(typed)),
            Then::Account => self.out(Out::LinkAccount(typed)),
        }
    }
}
