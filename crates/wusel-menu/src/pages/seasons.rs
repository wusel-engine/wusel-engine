// SPDX-License-Identifier: GPL-3.0-or-later

//! The best lists of Settlers IV: who had the largest army, and a match to get into them. Everything in it is fixed
//! (`wusel_match::season`) but the list, which is the time it takes and the goods at the start, and the tribe.

use super::List as Rows;
use crate::{
    menu::{Menu, Over, Then},
    out::{Out, SeasonStep},
    words::plain,
    world::*,
};
use std::rc::Rc;
use wusel_input::action::Action;
use wusel_match::{
    GameId,
    season::{Army, Entry, List, MAPS, TRIBES},
    setup::Tribe,
};
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

/// How the names of the rows begin.
const ROW: &str = "season:";

#[derive(Default)]
pub struct Shown {
    pub rows: Rows,
    list: List,
    /// Of this tribe only.
    tribe: Option<u8>,
    /// Whom somebody wants to play; `None`: as last time.
    own: Option<u8>,
    /// Instead of the list the own matches.
    tries: bool,
}

impl Menu {
    /// The way to the lists, on the first page of Settlers IV.
    pub(crate) fn to_seasons(&self, g: GameId) -> Option<Item> {
        let there = g == GameId::S4 && self.world.season.is_some() && self.key_games().contains(&g);
        there.then(|| self.button("seasons", "seasons", None, Rank::Normal))
    }

    /// Which list is looked at.
    fn season_board(&self) -> Board {
        let at = &self.at.seasons;
        Board { map: MAPS[0].into(), list: at.list, tribe: at.tribe }
    }

    /// The page is there, or shows another list.
    pub(crate) fn look_at_board(&mut self) {
        self.at.seasons.rows = Rows::default();
        self.out(Out::Season(SeasonStep::Look(self.season_board())));
    }

    /// Whom somebody plays who begins now.
    fn season_tribe(&self) -> u8 {
        let last = || TRIBES.into_iter().find(|n| tribe_tag(Tribe { game: GameId::S4, number: *n }) == self.world.last_tribe);
        self.at.seasons.own.or_else(last).unwrap_or(TRIBES[0])
    }

    fn season_rows(&self) -> &[Entry] {
        match &self.world.season {
            Some(s) if s.board == self.season_board() => if self.at.seasons.tries { &s.tries } else { &s.rows },
            _ => &[],
        }
    }

    fn season_row(&self, name: &str) -> Option<&Entry> {
        self.season_rows().get(name.strip_prefix(ROW)?.parse::<usize>().ok()?)
    }

    /// What is chosen; at first the place of whoever sits here.
    fn season_chosen(&self) -> Rows {
        let own = self.season_rows().iter().position(|e| e.own).filter(|_| !self.at.seasons.tries);
        Rows { at_first: own.map(|n| format!("{ROW}{n}")).unwrap_or_default(), ..self.at.seasons.rows.clone() }
    }

    fn season_items(&self) -> Items {
        let (at, rows) = (&self.at.seasons, self.season_rows());
        let item = |(n, e): (usize, &Entry)| {
            let tribe = self.tribe_name(Tribe { game: GameId::S4, number: e.tribe });
            let (badge, name) = match at.tries {
                true => (String::new(), Menu::line(&[&tribe, &self.days_ago(e.at.try_into().unwrap_or(0))])),
                false => ((n + 1).to_string(), e.name.clone()),
            };
            let sign = if e.checked { Some(Sign::Check) } else { (e.own && !at.tries).then_some(Sign::Person) };
            let of = |n: usize| e.armies.map_or_else(String::new, |a| a[n].might.to_string());
            let cells: Vec<Rc<str>> = vec![of(0).into(), of(1).into(), e.result.to_string().into()];
            // (where there is no room for columns)
            let note = format!("{} {}", self.t("seasons-might"), e.result).into();
            Item { badge: badge.into(), sign, note, cells: cells.into(), ..Item::new(self.id(&format!("{ROW}{n}")), &name) }
        };
        let mut items = Items::new("season-rows", rows.iter().enumerate().map(item).collect());
        items.chosen = self.chosen_at(&items, &self.season_chosen());
        let head = |id: &str, name: String| Head { id: self.id(&format!("head:{id}")), name: name.into(), wide: 0.0, short: false, sorts: false, falls: false };
        let [first, second] = at.list.minutes();
        let minute = |n: u32| self.tw("seasons-minute", &[("n", &n.to_string())]);
        let name = self.t(if at.tries { "seasons-match" } else { "seasons-player" });
        items.titled([head("seasons-player", name), head("seasons-first", minute(first)), head("seasons-second", minute(second)), self.titled("seasons-might")])
    }

    fn army_lines(&self, minute: u32, a: &Army) -> String {
        let n = |n: u32| n.to_string();
        let [one, two, three] = a.soldiers.map(n);
        let head = self.tw("seasons-measured", &[("n", &n(minute)), ("might", &n(a.might))]);
        let who = self.tw("seasons-soldiers", &[("one", &one), ("two", &two), ("three", &three)]);
        let rest = self.tw("seasons-strength", &[("strength", &n(a.strength)), ("mana", &n(a.mana))]);
        format!("*{head}*\n{who}\n{rest}")
    }

    /// What an army is worth, and what is the same for everybody.
    fn season_rules(&self) -> String {
        let [first, last] = self.at.seasons.list.minutes();
        let goods = self.t(if self.at.seasons.list == List::Hghg { "seasons-hghg" } else { "seasons-hglg" });
        let counts = self.tw("seasons-counts", &[("n", &first.to_string())]);
        let fixed = self.tw("seasons-fixed", &[("n", &last.to_string())]);
        format!("*{}*\n{goods} {}\n\n{}", self.t("seasons-map"), plain(&fixed), plain(&counts))
    }

    pub(crate) fn seasons(&self) -> Page {
        let p = Page::new("seasons", "seasons", &self.t("seasons"));
        let Some(s) = &self.world.season else { return p.with("story", self.empty("seasons-none", "seasons-none-text")) };
        let at = &self.at.seasons;
        let names = List::ALL.map(|l| {
            let [first, second] = l.minutes().map(|n| n.to_string());
            self.tw("seasons-tab", &[("list", l.name()), ("first", &first), ("second", &second)])
        });
        let tabs = Pick { tabs: true, ..self.pick("season-list", "", names.into(), List::ALL.iter().position(|l| *l == at.list).unwrap_or(0)) };
        let tribes = TRIBES.map(|number| self.tribe_name(Tribe { game: GameId::S4, number }));
        let place = |t: u8| TRIBES.iter().position(|n| *n == t);
        let every = std::iter::once(self.t("seasons-all")).chain(tribes.iter().cloned()).collect();
        let kinds = vec![self.t("seasons-best"), self.tw("seasons-tries", &[("n", &s.tries.len().to_string())])];
        let mut p = p
            .with("tabs", Body::Pick(tabs))
            .with("kind", Body::Pick(self.pick("season-kind", "", kinds, at.tries.into())))
            .with("filter", Body::Pick(self.pick("season-tribe", "", every, at.tribe.and_then(place).map_or(0, |n| n + 1))));

        let note = match s.lists {
            _ if at.tries => String::new(),
            Lists::Here => self.t("seasons-here"),
            Lists::Closed => self.t("seasons-closed"),
            Lists::Open => self.state(&s.state, "seasons-reading").unwrap_or_default(),
        };
        p = p.note(&note);

        let (items, rows) = (self.season_items(), self.season_chosen());
        let seen = self.seen_row(&items, &rows).and_then(|n| self.season_row(&n));
        p = match seen {
            Some(e) => {
                let mut text: Vec<String> = Vec::new();
                if let Some(a) = &e.armies {
                    text.extend(at.list.minutes().iter().zip(a).map(|(n, a)| self.army_lines(*n, a)));
                }
                if e.checked {
                    text.push(self.t("seasons-checked"));
                }
                text.push(self.season_rules());
                let tribe = self.tribe_name(Tribe { game: GameId::S4, number: e.tribe });
                let story = Body::Story { title: Menu::line(&[&e.name, &tribe]).into(), text: text.join("\n\n").into(), pic: self.pic(Picture::Map(season_map())) };
                let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
                p.with("list", Body::Items(items.clone())).with("story", story).first(first)
            }
            None => p.with("story", Body::Story { title: self.t("seasons-empty").into(), text: self.season_rules().into(), pic: None }),
        };

        // (right above the button that begins)
        let own = self.pick("season-own", "seasons-own", tribes.into(), place(self.season_tribe()).unwrap_or(0));
        let chosen = self.chosen_row(&items, &rows).and_then(|n| self.season_row(&n));
        let mut act = vec![self.main("season-play", "seasons-play", Some(Sign::Play))];
        act.push(self.small_if(chosen.is_some_and(|e| !e.recording.is_empty()), "season-watch", "seasons-watch", Some(Sign::Film)));
        if s.lists == Lists::Open {
            act.push(if s.enter == Some(true) { self.small("season-keep", "seasons-keep", None) } else { self.small("season-enter", "seasons-enter", None) });
        }
        p.with("level", Body::Pick(own)).with("act", Body::Items(Items::new("season-act", act))).with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    pub(crate) fn on_seasons(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "season-list") => {
                self.at.seasons.list = List::ALL[(*n).min(1)];
                self.look_at_board();
            }
            (What::Choose(n), "season-kind") => (self.at.seasons.tries, self.at.seasons.rows) = (*n > 0, Rows::default()),
            (What::Choose(n), "season-tribe") => {
                let tribe = n.checked_sub(1).and_then(|n| TRIBES.get(n)).copied();
                // (whoever looks at the list of a tribe wants to play that)
                (self.at.seasons.tribe, self.at.seasons.own) = (tribe, tribe.or(self.at.seasons.own));
                self.look_at_board();
            }
            (What::Choose(n), "season-own") => self.at.seasons.own = TRIBES.get(*n).copied(),
            (What::Press, "season-play") => {
                let Some(s) = &self.world.season else { return };
                if s.lists == Lists::Open && s.enter.is_none() {
                    let q = self.question("seasons-ask", "seasons-ask-text", &["cancel", "seasons-ask-no", "seasons-ask-yes"]);
                    return self.over(ui, None, Place::Center, Over::Ask(q, Then::Season));
                }
                self.play_season(ui);
            }
            (What::Press, "season-enter" | "season-keep") => self.enter_seasons(name == "season-enter"),
            (What::Press, "season-watch") => self.watch_season(),
            (What::Press, _) if name.starts_with(ROW) => {
                self.at.seasons.rows = self.season_chosen();
                if self.choose_row("seasons", &self.season_items(), name) {
                    self.watch_season();
                }
            }
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// Whether results are entered from now on.
    pub(crate) fn enter_seasons(&mut self, on: bool) {
        if let Some(s) = &mut self.world.season {
            s.enter = Some(on);
        }
        self.out(Out::Season(SeasonStep::Enter(on)));
    }

    pub(crate) fn play_season(&mut self, ui: &mut Ui) {
        let (board, tribe) = (self.season_board(), self.season_tribe());
        self.out_alone(ui, Out::Season(SeasonStep::Play { map: board.map, list: board.list, tribe }));
    }

    fn watch_season(&mut self) {
        let chosen = self.chosen_row(&self.season_items(), &self.season_chosen()).and_then(|n| self.season_row(&n)).cloned();
        if let Some(e) = chosen.filter(|e| !e.recording.is_empty()) {
            self.out(Out::Season(SeasonStep::Watch(Box::new(e))));
        }
    }
}

/// The map of the season, for its picture.
fn season_map() -> std::path::PathBuf {
    wusel_match::season::file_of(MAPS[0])
}
