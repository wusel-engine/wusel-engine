// SPDX-License-Identifier: GPL-3.0-or-later

//! What lies over a page: short lists, one place of a match, answers.

use super::computers::{as_allowed, builds, is_a_plan, is_hard, is_usual, only_tribe, strength};
use super::named;
use crate::{
    menu::{COLORS_MORE, EXPERIMENTS, FOREIGN, Menu, PICTURES, Question, Then},
    out::{Out, SetupStep},
    words::plain,
    world::*,
};
use std::rc::Rc;
use wusel_formats::gfx::PLAYER_COLORS;
use wusel_match::{
    GameId,
    ai::{self, Cheat, Computer, Temper},
    setup::{DARK_TRIBE, Setup, Tribe, Wear, Wish},
};
use wusel_options::tribes;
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
    is_on_trial(t.home().game) || t.is_adopted() || is_hidden(s, t)
}

/// Offered only with "Show experimental things". (In a match of Settlers IV the host says who else can be played.)
fn is_hidden(s: &Setup, t: Tribe) -> bool {
    t.is_adopted() && !s.chooses_tribes() || t.game == GameId::S2 && s.rules() != GameId::S2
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
            _ if s.chooses_tribes() && t.game == GameId::S4 => true,
            _ if !self.offers_tribe(s, *t) || !trials && is_hidden(s, *t) => false,
            _ => !alone || t.game == s.rules() && !t.is_adopted(),
        };
        let tribes = s.all_tribes(n).into_iter().filter(|t| (!p.fixed || Some(*t) == p.tribe) && own(t)).map(Some);
        // (one that somebody else of the team has, or that has no room, is there to read why)
        let refused = s.no_room_for(n, DARK_TRIBE) || s.stands_against(n, DARK_TRIBE).is_some();
        let taken = (!p.fixed && s.offered().contains(&DARK_TRIBE) && refused).then_some(Some(DARK_TRIBE));
        let mut all: Vec<Played> = chance.chain(tribes).chain(taken).map(|tribe| Played { tribe, guise: None }).collect();
        for (guise, usual) in s.guises(n).into_iter().filter(|g| !alone && trials && self.offers_tribe(s, g.0) || p.guise == Some(g.0)) {
            let variants = if p.guise == Some(guise) { s.variants(n, guise) } else { vec![usual] };
            let variants = variants.into_iter().filter(|v| !p.fixed || Some(*v) == p.tribe);
            all.extend(variants.map(|v| Played { tribe: Some(v), guise: Some(guise) }));
        }
        all.sort_by_key(|x| (x.kin(s), x.tribe.is_some_and(|t| is_hidden(s, t))));
        all
    }

    /// Of a game that is offered, or of the one that is played.
    fn offers_tribe(&self, s: &Setup, t: Tribe) -> bool {
        [t.game, t.home().game].into_iter().all(|g| g == s.rules() || self.world.offers(tag(g)))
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
        let there = || s.all_tribes(n).iter().any(|t| self.offers_tribe(s, *t) && is_hidden(s, *t)) || s.guises(n).iter().any(|g| self.offers_tribe(s, g.0));
        !self.experiments() && self.with_foreign() && s.place(n).is_some_and(|p| !p.fixed) && there()
    }

    /// Somebody has asked for the peoples of all games: in a room that is for the host to say.
    fn with_foreign(&self) -> bool {
        match &self.world.setup {
            Some(s) if !self.world.host() => s.options.iter().any(|o| o.0 == "guests" && o.1 != 0),
            _ => self.switched("guests").unwrap_or(self.world.only.is_none()),
        }
    }

    /// Computer players that only play tribes of other games are there with those, those on trial with the
    /// other experimental things, or if one of them plays already.
    pub(super) fn computers_here(&self, s: &Setup, n: u8) -> Vec<Computer> {
        let mut all = self.known_here(s, n);
        // (Settlers IV: the hard one is for Romans; whoever is there already is shown)
        let now = s.place(n).and_then(|p| p.computer.as_ref()).is_some_and(|x| x.level == 3 && (is_hard(x) || is_a_plan(x)));
        if !now && !self.can_be_hard(s, n) {
            all.retain(|c| !is_hard(c));
        }
        all
    }

    fn known_here(&self, s: &Setup, n: u8) -> Vec<Computer> {
        let mut all = s.computers(n);
        let now = s.place(n).and_then(|p| p.computer.as_ref());
        // (Settlers IV: three, and whoever is there already; a tribe that they cannot play has its own)
        if self.only_usual(s) && s.place(n).is_none_or(|p| p.tribe.is_none_or(|t| ai::get(ai::S4_OWN).is_some_and(|a| a.about().plays(t)))) {
            all.retain(|c| is_usual(c) || now.is_some_and(|x| (&x.ai, x.level) == (&c.ai, c.level)));
            return all;
        }
        // (whoever shows the plans has them all)
        if !self.experiments() && !self.at.free.showing {
            all.retain(|c| now.is_some_and(|x| x.ai == c.ai) || !ai::find(c).is_some_and(|a| a.is_on_trial()));
        }
        if self.with_foreign() || s.place(n).is_some_and(|p| p.fixed) {
            return all;
        }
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
        let more = || s.all_tribes(n).iter().any(|t| t.game != s.rules() && self.offers_tribe(s, *t) && (trials || !is_hidden(s, *t)));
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
                        // (not everywhere somebody knows it before)
                        _ if t == DARK_TRIBE && !s.campaign && wusel_options::value_in(&s.options, "dark_full") != 0 => (String::new(), self.t("dark-help")),
                        _ => (String::new(), String::new()),
                    };
                    // (nobody shall take for finished what is still being tried out)
                    let trial = p.guise.is_some() || on_trial(s, t);
                    // (our menus for the games say so beside every one of them)
                    let note = if trial && note.is_empty() && self.is_ours() { self.t("experimental") } else { note };
                    let help = if trial && !help.is_empty() { format!("{help} ({})", self.t("experimental")) } else { help };
                    let item = Item { note: note.into(), help: help.into(), sign: trial.then_some(Sign::Trial), ..item };
                    let item = Item { badge: badge(tag(t.home().game)).into(), pic: self.pic(Picture::Tribe(*shown)), ..named(item, &self.tribe_name(t)) };
                    if s.no_room_for(n, t) {
                        return Item { locked: true, help: self.t("dark-no-room").into(), ..item };
                    }
                    if let Some(o) = s.stands_against(n, t) {
                        let key = if s.place(o).is_some_and(|p| p.tribe == Some(t)) { "dark-taken" } else { "dark-alike" };
                        return Item { locked: true, help: self.tw(key, &[("name", &self.who_at(s, o))]).into(), ..item };
                    }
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

    /// Whether the host's tribes can be changed here and now.
    fn can_allow_tribes(&self, s: &Setup) -> bool {
        let o = self.world.options.iter().find(|o| o.key == tribes::KEY);
        self.world.host() && s.chooses_tribes() && o.is_some_and(|o| o.off.is_none()) && self.fixed_by(s, tribes::KEY).is_none()
    }

    /// The host's machine has the files of Settlers III.
    fn host_has_three(&self, s: &Setup) -> bool {
        if self.world.host() { self.world.installed("s3") } else { s.machines.iter().any(|m| m.number == 0 && m.has(GameId::S3)) }
    }

    /// One more tribe for everybody in a match of Settlers IV, or one less. One that is no Dark Tribe has to stay: a team
    /// can have only one of those.
    pub(crate) fn allow_tribe(&mut self, ui: &mut Ui, number: u8) {
        let Some(s) = self.world.setup.as_ref().filter(|s| self.can_allow_tribes(s)) else { return };
        let bit = (1 << number.min(15)) & tribes::ALL;
        let now = tribes::allowed(&s.options);
        if bit == 0 || bit & tribes::OF_THREE != 0 && now & bit == 0 && !self.host_has_three(s) {
            return;
        }
        if (now ^ bit) & !tribes::DARK == 0 {
            return ui.notify(&self.t("tribes-last"), 4.0);
        }
        self.allow_tribes(now ^ bit);
    }

    /// All of them at once, a bit for each.
    pub(crate) fn allow_tribes(&mut self, all: i32) {
        if self.world.setup.as_ref().is_some_and(|s| self.can_allow_tribes(s)) {
            self.option_of_match(tribes::KEY, &What::Slide(all as f32));
        }
    }

    /// Who can be played in this match of Settlers IV: each tribe is on or off by itself, and only the host changes that.
    pub(crate) fn allowed_tribes_sheet(&self) -> Option<Page> {
        let s = self.world.setup.as_ref().filter(|s| s.chooses_tribes())?;
        let (now, mine, three) = (tribes::allowed(&s.options), self.can_allow_tribes(s), self.host_has_three(s));
        let without: Vec<&str> = s.machines.iter().filter(|m| m.number != 0 && !m.has(GameId::S3)).map(|m| m.name.as_str()).collect();
        let name = |g: GameId| self.t(&format!("game-{}", tag(g)));
        let tile = |t: Tribe| {
            let home = t.home();
            let on = now & 1 << t.number != 0;
            let (note, locked) = match () {
                _ if home.game != GameId::S3 => (String::new(), false),
                // (one that is on can always be excluded)
                _ if !three => (self.tw("tribes-no-game", &[("game", &name(GameId::S3))]), !on),
                _ if !without.is_empty() => (self.tw("tribes-who-lacks", &[("names", &without.join(", "))]), false),
                _ => (self.t("experimental"), false),
            };
            let sign = if on { Some(Sign::Check) } else { None };
            let item = Item { note: note.into(), locked, sign, pic: self.pic(Picture::Tribe(home)), rank: Rank::Small, ..Item::new(self.id(&format!("allow:{}", t.number)), "") };
            named(item, &self.tribe_name(t))
        };
        let of_four = |numbers: &[u8]| numbers.iter().map(|n| tile(Tribe { game: GameId::S4, number: *n })).collect::<Vec<_>>();
        let adopted: Vec<u8> = GameId::S4.adopted().iter().map(|a| a.0).collect();
        let (own, others, dark) = (of_four(GameId::S4.tribes()), of_four(&adopted), of_four(&[DARK_TRIBE.number]));
        let heads = [
            (0, self.tw("tribes-of-four", &[("game", &name(GameId::S4))])),
            (own.len(), self.tw("tribes-of-three", &[("game", &name(GameId::S3))])),
            (own.len() + others.len(), self.tw("tribes-dark", &[("name", &self.tribe_name(DARK_TRIBE))])),
        ];
        let items: Vec<Item> = own.into_iter().chain(others).chain(dark).collect();
        let first = items.first()?.id;
        let heads: Vec<(usize, Rc<str>)> = heads.into_iter().map(|(n, h)| (n, h.into())).collect();
        let all = Items { heads: heads.into(), ..Items::new("allowed", items) };
        let text = if mine { self.t("tribes-never") } else { format!("{} {}", self.t("tribes-never"), self.t("host-decides")) };
        let mut act = vec![self.main("tribes-done", "tribes-done", None)];
        if mine {
            act.insert(0, Item { locked: now == tribes::OWN, ..self.small("tribes-own", "tribes-own", None) });
        }
        let page = Page::new("behind", "behind", &self.t("tribes-of-match")).with("tiles", Body::Items(all));
        let page = page.with("story", Body::Story { title: "".into(), text: text.into(), pic: None });
        Some(page.with("act", Body::Items(Items::new("allowed-act", act))).first(first))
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
            // a colour somebody plays with stays theirs, and nobody takes one that looks like it
            let why = match s.wear(n, c) {
                Wear::Taken(_) => Some(self.t("color-taken")),
                Wear::Alike(o) => Some(self.tw("color-alike", &[("name", &self.who_at(s, o))])),
                _ => None,
            };
            let item = Item { rank: Rank::Small, pic: Some(id(&format!("color:{c}"))), ..Item::new(self.id(&format!("{name}:{c}")), &self.color_name(c)) };
            match why {
                Some(why) => Item { locked: true, help: why.into(), ..item },
                None => item,
            }
        };
        let (named, now) = (PLAYER_COLORS.len(), s.place(n).map(|p| usize::from(p.color)));
        // (those with a name are enough for nearly everybody)
        let all = self.at.free.all_colors || s.places.len() > named || now.is_some_and(|c| c >= named);
        let mut items: Vec<Item> = (0..if all { s.colors() } else { named as u8 }).map(make).collect();
        if !all {
            items.push(Item { rank: Rank::Small, sign: Some(Sign::Down), ..Item::new(self.id(COLORS_MORE), &self.t(COLORS_MORE)) });
        }
        Items { chosen: now, ..Items::new(name, items) }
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
        if cell == "seen-as" {
            return Some((self.t("seen-as"), self.seen_items()?));
        }
        let own = cell.starts_with("balance:") || ["filter:group", "filter:show", "map-from", "map-sea", "library-group", "library-players", "source-what", "category", "group", "tribe", "compare:peoples"].contains(&cell);
        let page = match self.list_on(cell) {
            Some(p) => p,
            None if !own => return None,
            None if cell == "filter:group" && self.page() == "presets" => self.filter_sheet(),
            None => self.shown(),
        };
        let (title, names, at) = page.parts.iter().find_map(|p| match &p.body {
            Body::Pick(k) if k.id == id(cell) => Some((k.name.clone(), k.names.clone(), k.at)),
            Body::Options(all) => all.iter().find(|e| e.id == id(cell)).and_then(|e| match &e.value {
                Value::Choice { names, at } | Value::Few { names, at } => Some((e.name.clone(), names.clone(), *at)),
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
            "seen-as" => return self.seen_chosen(choice),
            // as if somebody had gone there with the arrows (on the page itself it need not stand)
            "filter:group" | "filter:balance" | "filter:show" | "map-from" | "map-sea" | "library-group" | "category" | "group" | "tribe" | "compare:peoples" | "opt:goal" | "wl-goal" => {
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
            return match people.and_then(|t| Some((t, self.game_lacking(t)?))) {
                Some((t, game)) => self.lacks(ui, t, game),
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

    /// The game whose files are missing here for this tribe: the one it plays by, or the one it comes from.
    fn game_lacking(&self, t: Tribe) -> Option<GameId> {
        t.touches().into_iter().find(|g| !self.world.installed(tag(*g)))
    }

    fn lacks(&mut self, ui: &mut Ui, t: Tribe, game: GameId) {
        let text = format!("{}\n\n{}", self.tw("campaign-no-game", &[("game", &self.t(&format!("game-{}", tag(game))))]), self.t("files-how"));
        self.no_files(ui, &self.tribe_name(t), text, tag(game));
    }

    fn set_tribe(&mut self, ui: &mut Ui, n: u8, choice: usize) {
        let Some(s) = &self.world.setup else { return };
        let Some(Played { tribe, guise }) = self.tribe_choices(s, n).get(choice).copied() else { return };
        if let Some((t, game)) = [guise, tribe].into_iter().flatten().find_map(|t| Some((t, self.game_lacking(t)?))) {
            return self.lacks(ui, t, game);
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
        // (what the usual one builds is chosen below: here are its levels)
        let builds = if host && own.is_none() && !s.campaign && !self.only_usual(s) { builds(&self.computers_here(s, n)) } else { Vec::new() };
        if host && own.is_none() {
            let mut offered = self.computers_here(s, n);
            offered.retain(|c| c.ai == ai::S4_OWN || !builds.iter().any(|b| b.ai == c.ai));
            let now = p.computer.as_ref().map(|c| if is_a_plan(c) { Computer::new(ai::S4_OWN, c.level) } else { c.clone() });
            let (lines, there) = self.computer_lines("ai", &offered, now.as_ref());
            let all_lines = lines.len();
            chosen = there.map(|c| main.len() + c);
            main.extend(lines);
            // (it stands there, but cannot be taken yet)
            let last = offered.iter().filter(|c| c.ai == ai::S4_OWN).count();
            if last == 2 && !self.can_be_hard(s, n) {
                let hard = Computer::new(ai::S4_OWN, 3);
                let name = self.own_name_of(&hard).unwrap_or_else(|| self.computer_name(&hard));
                let later = Item { sign: Some(strength(&hard)), note: self.t("hard-later").into(), help: self.t("hard-romans").into(), locked: true, rank: Rank::Small, ..Item::new(self.id("hard-later"), &name) };
                let at = main.len() - all_lines + last;
                main.insert(at, later);
                chosen = chosen.map(|c| c + usize::from(c >= at));
            }
            let here = s.seat_of(n);
            for (seat, name) in s.seats() {
                if here == Some(seat) {
                    chosen = Some(main.len());
                }
                let name = self.words_of(name);
                let help = self.tw("mode-seat", &[("name", &name)]);
                let sign = Some(Sign::Computer);
                main.push(Item { sign, help: help.into(), rank: Rank::Small, ..Item::new(self.id(&format!("seat:{seat}")), &name) });
            }
            if !people && here.is_none() {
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
        // (watching a computer player, somebody may let another plan play here than at the opponent's place)
        if own.is_some() && self.at.free.showing {
            let all = super::computers::builds(&self.computers_here(s, n));
            let names = std::iter::once(self.t("showcase-same")).chain(self.build_names(&all)).collect();
            let at = self.at.free.shown_here.as_ref().and_then(|c| all.iter().position(|b| b.ai == c.ai)).map_or(0, |at| at + 1);
            if !all.is_empty() {
                page = page.with("build", Body::Pick(self.pick("show-build", "build", names, at)));
            }
        }
        if let Some(c) = &p.computer {
            if let Some(at) = builds.iter().position(|b| b.ai == c.ai) {
                page = page.with("build", Body::Pick(self.pick("build", "build", self.build_names(&builds), at)));
            }
            if host && !s.campaign && ai::find(c).is_some_and(|a| a.has_tempers()) {
                let at = Temper::ALL.iter().position(|t| *t == p.temper).unwrap_or_default();
                page = page.with("temper", Body::Pick(self.pick("temper", "temper", self.temper_names(), at)));
            }
            page = page.with("story", self.computer_story(s, n, c));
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
            // (those of Settlers IV have another switch for that)
            let twice = |x: &Cheat| *x == Cheat::Start && c.ai == ai::S4_OWN && !self.experiments() && !c.cheats.contains(x);
            let choice = |x: &&Cheat| !always.contains(x) && !twice(x);
            let switch = |x: &Cheat| {
                let (name, help) = self.cheat_switch(*x);
                Entry::new(self.id(&format!("cheat:{}", x.name())), &name, &help, Value::Switch(c.cheats.contains(x)))
            };
            let goods = s.has_start_goods(n).filter(|_| !is_hard(c)).map(|on| Entry::new(self.id("start-goods"), &self.t("start-goods"), &self.t("start-goods-help"), Value::Switch(on)));
            let most = s.most_soldiers(n).map(|most| {
                let value = Value::Slider { v: most.into(), from: 0.0, to: wusel_match::setup::Place::MOST_SOLDIERS.into(), step: 10.0, unit: "".into() };
                Entry::new(self.id("most-soldiers"), &self.t("most-soldiers"), &self.t("most-soldiers-help"), value)
            });
            let entries: Vec<Entry> = goods.into_iter().chain(most).chain(about.choices.iter().filter(choice).map(switch)).collect();
            if !entries.is_empty() {
                page = page.with("cheats", Body::Options(entries.into()));
            }
            // (the usual one has a line for each of its levels)
            let levels = &about.levels;
            if levels.len() > 1 && !is_a_plan(c) && !self.only_usual(s) && s.computers(n).first().is_none_or(|usual| usual.ai != c.ai) {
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

    /// The same, where one level of it has more to say of itself.
    pub(crate) fn about_computer(&self, c: &Computer, a: &ai::About) -> String {
        self.known(&format!("ai-{}-{}-text", c.ai, c.level), &[]).unwrap_or_else(|| self.ai_text(a))
    }

    pub(crate) fn ai_text(&self, a: &ai::About) -> String {
        self.known(&format!("ai-{}-text", a.id), &[]).unwrap_or_else(|| a.text.clone())
    }

    /// Who the computer player of a place is and how it cheats: from the place
    /// itself, guests may not have that one.
    fn computer_story(&self, s: &Setup, n: u8, c: &Computer) -> Body {
        let known = ai::find(c);
        let about = known.as_ref().map(|a| a.about());
        let mut text = Vec::new();
        if let Some(a) = about {
            if !a.author.is_empty() {
                text.push(plain(&self.tw("by", &[("name", &a.author)])));
            }
            text.push(plain(&self.about_computer(c, a)));
        }
        if known.as_ref().is_some_and(|a| !a.has_tempers()) {
            text.push(self.t("temper-own"));
        }
        match s.has_start_goods(n) {
            Some(_) if is_hard(c) => {
                text.push(self.t("start-goods-hard"));
                if self.hard_is_roman(s) && s.place(n).is_some_and(|p| p.tribe.is_none()) {
                    text.push(self.t("hard-by-chance"));
                }
            }
            Some(false) => text.push(self.t("start-goods-off")),
            _ => {}
        }
        if c.ai == ai::S4_OWN && !self.can_be_hard(s, n) {
            text.push(self.t("hard-romans"));
        }
        if let Some(most) = s.most_soldiers(n).filter(|most| *most > 0) {
            text.push(format!("{}: {most}", self.t("most-soldiers")));
        }
        text.push(self.cheat_text(&c.cheats, c.head(), if c.ai == ai::S4_OWN { "strength-so" } else { "bonus-so" }));
        text.push(self.handicap_text(s.handicap(n)));
        text.retain(|t| !t.is_empty());
        Body::Story { title: self.with_bonus(s, n, c, self.computer_name(c)).into(), text: text.join("\n\n").into(), pic: None }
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
                    let new = as_allowed(Computer::new(&old.ai, *l as u8 + 1), &old);
                    self.set_by_hand(n, Some(new));
                }
                return false;
            }
            (What::Choose(b), "show-build") => {
                let other = s.places.iter().find_map(|p| p.computer.clone());
                let new = b.checked_sub(1).and_then(|b| builds(&self.computers_here(s, n)).get(b).cloned());
                self.at.free.shown_here = new.map(|c| other.map_or(c.clone(), |o| Computer::like(&c.ai, &o)));
                return false;
            }
            (What::Choose(b), "build") => {
                let all = builds(&self.computers_here(s, n));
                if let (Some(old), Some(new)) = (s.place(n).and_then(|p| p.computer.clone()), all.get(*b)) {
                    let new = as_allowed(Computer::like(&new.ai, &old), &old);
                    // (one that plays a single tribe plays that one)
                    let only = only_tribe(&new);
                    self.set_by_hand(n, Some(new));
                    if let Some(tribe) = only {
                        self.change(|s| _ = s.give_guise(n, Some(tribe), None));
                    }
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
            (What::Switch(on), "start-goods") => {
                let on = *on;
                self.at.free.by_hand.insert(n);
                self.change(|s| _ = s.set_start_goods(n, on));
                return false;
            }
            (What::Slide(v), "most-soldiers") => {
                let most = v.round().clamp(0.0, f32::from(wusel_match::setup::Place::MOST_SOLDIERS)) as u16;
                self.change(|s| _ = s.set_most_soldiers(n, most));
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
                let mine = s.person(0, local).and_then(|p| p.place);
                self.change(|s| {
                    // (a script's own player goes where they were, or to a free place)
                    if let Some(seat) = s.seat_of(n).map(str::to_owned) {
                        let free = |m: &u8| *m != n && s.place(*m).is_some_and(|p| !p.closed) && !s.taken(*m);
                        let to = mine.or_else(|| (1..=s.places.len() as u8).rev().find(free));
                        if !to.is_some_and(|to| s.move_seat(&seat, to)) || mine.is_some() {
                            return;
                        }
                    }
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
            (What::Press, COLORS_MORE) => {
                self.at.free.all_colors = true;
                return false;
            }
            (What::Press, _) => {
                if name == "others" {
                    self.at.free.others ^= true;
                } else if let Some(seat) = name.strip_prefix("seat:") {
                    self.change(|s| _ = s.move_seat(seat, n));
                } else if let Some(line) = name.strip_prefix("ai:") {
                    let (ai, level) = super::computers::behind(line);
                    let levels = s.computers(n).iter().filter(|c| c.ai == ai).count();
                    let old = s.place(n).and_then(|p| p.computer.as_ref()).map(|c| c.level).filter(|l| usize::from(*l) <= levels);
                    let level = level.or(old).unwrap_or(levels.div_ceil(2) as u8);
                    // (another level of the usual one still builds by the plan that was chosen)
                    let plan = s.place(n).and_then(|p| p.computer.as_ref()).filter(|c| ai == ai::S4_OWN && is_a_plan(c));
                    let new = Computer::new(plan.map_or(ai, |c| c.ai.as_str()), level);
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
        if then == Then::Cheats {
            return self.out(Out::Cheats(answer > 0));
        }
        if then == Then::Solid {
            return self.out(Out::Solid(answer > 0));
        }
        if let Then::Buy(source, _) = &then {
            // (what they read now ends like any other page)
            let bare = std::mem::take(&mut self.world.bare);
            return match answer {
                0 if bare => self.out(Out::Solid(false)),
                0 => {}
                _ => self.show_source(ui, source),
            };
        }
        if let Then::Finer(_) | Then::FinerAgain = then {
            if let (Then::Finer(Some(step)), true) = (&then, answer > 0) {
                self.set_graphics(ui, *step);
            }
            return self.finer_answered(ui, answer > 0);
        }
        if then == Then::Away {
            return self.out(Out::Away([Away::Stay, Away::Leave, Away::Save][answer.min(2)]));
        }
        if then == Then::Desktop {
            return self.out(Out::DesktopIcon(answer > 0));
        }
        if then == Then::Read {
            return self.news_seen();
        }
        if then == Then::Odd {
            return self.odd_answered(ui, answer);
        }
        if let Then::Shorter(folder) = then {
            return self.out(match answer {
                0 => Out::Installing(SetupStep::Choose),
                _ => Out::Folder { tag: "setup".into(), folder },
            });
        }
        if then == Then::StartOver {
            return self.out(Out::StartOver);
        }
        if answer == 0 {
            return;
        }
        let typed = text.trim().to_string();
        match then {
            Then::Client | Then::Nothing | Then::Away | Then::Cheats | Then::Solid | Then::Buy(..) | Then::Finer(_) | Then::FinerAgain | Then::Read | Then::StartOver | Then::Desktop | Then::Odd | Then::Shorter(_) => {}
            Then::Do(all) => all.into_iter().for_each(|o| self.out(o)),
            Then::Season => {
                self.enter_seasons(answer > 1);
                self.play_season(ui);
            }
            Then::OddMaps => self.out(Out::AskReport),
            Then::Wrong(text) => self.report_wrong(ui, &text),
            Then::Source(id) => self.show_source(ui, &id),
            Then::Update => self.take_update(ui),
            Then::Offer => self.offer_answered(ui, answer),
            Then::Experiments(wanted) => self.show_experiments(ui, wanted),
            Then::OpenAnyway(campaign, mission) => self.open_anyway(ui, &campaign, &mission, answer == 1),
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
            Then::Account => self.out(Out::NewAccount(typed)),
            Then::Link if typed.is_empty() => {}
            Then::Link => self.out(Out::LinkAccount(typed)),
            Then::Code(_) => self.out(Out::ShowCode),
            // (they have an account elsewhere: its name comes with it)
            Then::GoOnline(_) if answer == 1 => self.ask_code(ui),
            Then::GoOnline(then) => self.go_online(ui, typed, then),
        }
    }
}
