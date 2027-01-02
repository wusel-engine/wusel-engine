// SPDX-License-Identifier: GPL-3.0-or-later

//! What was chosen last is there again the next time. The menu says what is worth keeping
//! ([`Out::Remember`]), the client keeps it and gives it back in `World::memory`. And whole matches
//! that somebody has given a name ([`Plan`]): one kind of template for every page that arranges one.
//!
//! Everything is read piece by piece: what a release does not understand is as if it had never been
//! chosen, and nothing else is lost.

use crate::{
    menu::Menu,
    out::Out,
    pages::{chance::{Played, Wish}, numbers, report::Along, shelf::Which},
    shared,
    world::*,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};
use wusel_mapkeys::MapKey;
use wusel_match::{GameId, ai::Computer, setup::Setup};
use wusel_options::{BUILTIN, base_of, clean_name, tribes};
use wusel_ui::ui::What;

/// See `World::memory`.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Memory {
    /// What stands on the page of a free game: it comes back by itself.
    pub now: Option<Plan>,
    /// The match that was begun last.
    pub last: Option<Plan>,
    pub random: Random,
    pub new_map: Option<NewMap>,
    /// The files of the maps that somebody has given a star.
    pub stars: BTreeSet<String>,
    /// How the lists were left, by the kind of their page.
    pub lists: BTreeMap<String, Left>,
    /// The computer player for all places.
    pub computer: Option<Computer>,
    /// Group of the statistics of a match.
    pub table: usize,
    /// Briefings are not read aloud by themselves.
    pub quiet: bool,
    /// What goes along with a report.
    pub report: Along,
}

/// The page of random maps.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Random {
    pub recipe: Option<Recipe>,
    /// What somebody played on or worked on last.
    pub last: Option<Recipe>,
    /// Which part of the settings was open.
    pub group: usize,
    /// As in the workshop: settings whose lock was turned, and [`SEED`].
    pub locks: BTreeSet<String>,
    /// With which values the page began then: [`BEGINNING`]. Whoever had only looked at it before
    /// they changed gets the new ones.
    pub beginning: u8,
    /// The key of Settlers IV that stands on its page, and what a match on it begins with.
    pub key: Option<String>,
    pub wish: Wish,
    /// The random maps that were played on, the last one first.
    pub played: Vec<Played>,
}

/// 0: the usual values of all settings. 1: a template, two teams in the west and in the east.
pub const BEGINNING: u8 = 1;

/// In the locks: the random number stays, too.
pub const SEED: &str = "seed";

/// The page of a new map.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NewMap {
    /// `s4`
    pub game: String,
    pub width: u32,
    pub height: u32,
    pub players: u8,
    /// As in `Out::NewMap`.
    pub ground: String,
}

/// How a list was left. (What was searched for is not kept: whoever comes back wants to see what
/// there is.)
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Left {
    /// `s2`; empty: all games.
    pub game: String,
    /// Of the presets.
    pub group: String,
    /// Which choice of each filter, if not the first.
    pub filters: BTreeMap<String, usize>,
}

/// A match as somebody has arranged it, or only a random map (then there is no setup).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Plan {
    /// Of its file.
    #[serde(skip)]
    pub id: String,
    pub name: String,
    pub star: bool,
    /// Seconds since 1970; 0: never.
    pub used: u64,
    pub added: u64,
    /// From somebody else.
    pub received: bool,
    pub setup: Option<Setup>,
    /// The map here; its name for others.
    pub path: Option<PathBuf>,
    pub file: String,
    /// How a random map was made.
    pub recipe: Option<Recipe>,
    /// The preset whose rules counted; empty: one that is not here.
    pub preset: String,
    /// It was chosen for this match, and is not the one that counts everywhere.
    pub apart: bool,
    /// What this match had in other ways than that preset.
    pub own: BTreeMap<String, i32>,
    /// The host has drawn the areas of the teams.
    pub drawn: bool,
    /// Somebody has chosen the goods at the start. `None`: from a version that did not know.
    pub goods_chosen: Option<bool>,
    /// Free places have computer players by themselves; as `goods_chosen`.
    pub filled: Option<bool>,
    /// The bonus of a computer player is what somebody has chosen; else from a version in which many had it by themselves.
    pub bonus_chosen: bool,
    /// The places that somebody has arranged one by one ([`Free::by_hand`](crate::pages::free::Free)).
    pub by_hand: BTreeSet<u8>,
    pub door: Door,
}

/// One entry, or what would be there if nobody had ever chosen.
fn part<T: DeserializeOwned + Default>(v: &Value, key: &str) -> T {
    v.get(key).and_then(|v| T::deserialize(v).ok()).unwrap_or_default()
}

impl Memory {
    pub fn read(v: &Value) -> Memory {
        let random = v.get("random").unwrap_or(&Value::Null);
        Memory {
            now: v.get("now").and_then(Plan::read),
            last: v.get("last").and_then(Plan::read),
            random: Random { recipe: part(random, "recipe"), last: part(random, "last"), group: part(random, "group"), locks: part(random, "locks"), beginning: part(random, "beginning"), key: part(random, "key"), wish: part(random, "wish"), played: part(random, "played") },
            new_map: part(v, "new_map"),
            stars: part(v, "stars"),
            lists: part(v, "lists"),
            computer: part(v, "computer"),
            table: part(v, "table"),
            quiet: part(v, "quiet"),
            report: part(v, "report"),
        }
    }

    pub fn to_json(&self) -> Value {
        json!(self)
    }
}

impl Plan {
    /// `None`: nothing in it can be played.
    pub fn read(v: &Value) -> Option<Plan> {
        let mut p = Plan {
            id: String::new(),
            name: clean_name(&part::<String>(v, "name")),
            star: part(v, "star"),
            used: part(v, "used"),
            added: part(v, "added"),
            received: part(v, "received"),
            setup: part(v, "setup"),
            path: part(v, "path"),
            file: part(v, "file"),
            recipe: part(v, "recipe"),
            preset: part(v, "preset"),
            apart: part(v, "apart"),
            own: part(v, "own"),
            drawn: part(v, "drawn"),
            goods_chosen: part(v, "goods_chosen"),
            filled: part(v, "filled"),
            bonus_chosen: part(v, "bonus_chosen"),
            by_hand: part(v, "by_hand"),
            door: part(v, "door"),
        };
        // (options that were a switch of their own when this was kept: the setup knows what became of them)
        for (switch, choice, _) in wusel_options::BECAME {
            let was = p.own.remove(*switch).is_some() || p.own.contains_key(*choice);
            let now = p.setup.iter().flat_map(|s| &s.options).find(|o| o.0 == *choice);
            if let Some((key, v)) = now.filter(|_| was) {
                p.own.insert(key.clone(), *v);
            }
        }
        (p.setup.as_ref().is_some_and(|s| !s.places.is_empty()) || p.recipe.is_some()).then_some(p)
    }

    pub fn to_json(&self) -> Value {
        json!(self)
    }

    /// The game of its map.
    pub fn game(&self) -> GameId {
        self.setup.as_ref().map(|s| s.map.game).or(self.recipe.as_ref().map(|r| r.game)).unwrap_or_default()
    }

    /// For others: nothing about this machine, its network or about people. The rules are written by
    /// name, like a preset ([`shared::to_json`]).
    pub(crate) fn to_share(&self, options: &[Opt]) -> Value {
        let mut out = json!({ "name": self.name, "recipe": self.recipe });
        let Some(s) = &self.setup else { return out };
        let mut s = s.to_keep();
        s.people.iter_mut().for_each(|p| (p.name, p.device) = Default::default());
        let rules: Vec<Opt> = options.iter().filter(|o| o.rule).cloned().collect();
        let mut p = Preset { name: s.called.name.clone(), base: base_of(&s.called.id).unwrap_or(0), ..Preset::default() };
        for o in &rules {
            if let Some(v) = s.options.iter().find(|v| v.0 == o.key) {
                p.set(o, v.1);
            }
        }
        p.numbers = s.changes.iter().filter(|c| !c.1.is_empty()).map(|(g, c)| (tag(*g).to_string(), c.clone())).collect();
        out["rules"] = shared::to_json(&p, &rules);
        (s.options, s.changes) = Default::default();
        out["setup"] = json!(s);
        out["file"] = json!(self.file);
        out["drawn"] = json!(self.drawn);
        out
    }

    /// What somebody has shared, and the names of what is not known or not possible here.
    pub(crate) fn of_shared(v: &Value, options: &[Opt], numbers: &[Numbers]) -> Option<(Plan, Vec<String>)> {
        // (only what is written for others)
        let known = ["name", "setup", "file", "recipe", "drawn"];
        let mine: serde_json::Map<String, Value> = v.as_object()?.iter().filter(|e| known.contains(&e.0.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
        let mut p = Plan::read(&Value::Object(mine))?;
        // (a path that somebody has smuggled in leads nowhere)
        p.file = p.file.rsplit(['/', '\\']).next().unwrap_or("").chars().take(120).collect();
        p.received = true;
        let mut strange = Vec::new();
        if let Some(s) = &mut p.setup {
            if s.campaign {
                return None;
            }
            *s = s.to_keep();
            let rules: Vec<Opt> = options.iter().filter(|o| o.rule).cloned().collect();
            let read = shared::from_json(v.get("rules").cloned().unwrap_or_else(|| json!({ "base": BUILTIN[0] })), &rules, numbers)?;
            strange.extend(read.unknown);
            strange.extend(read.limited);
            s.options = rules.iter().filter(|o| o.presets.is_some()).map(|o| (o.key.clone(), read.preset.value(o))).collect();
            s.changes = GameId::ALL.into_iter().filter_map(|g| Some((g, read.preset.numbers.get(tag(g))?.clone()))).collect();
        }
        Some((p, strange))
    }
}

/// The lists whose game stays chosen.
const LISTS: [&str; 9] = ["campaigns", "maps", "library", "saves", "replays", "numbers", "chains", "book", "online"];

impl Menu {
    // ---- what to keep ----

    /// How this match differs from the preset for matches.
    pub(crate) fn own_rules(&self, s: &Setup) -> BTreeMap<String, i32> {
        let Some(p) = self.rules_preset() else { return BTreeMap::new() };
        let rules = self.world.options.iter().filter(|o| o.rule && o.presets.is_some());
        // (a proposed peace time comes from the preset, too)
        let rules = rules.filter(|o| o.key != "peace_time" || !self.proposes_peace());
        let own = rules.filter(|o| o.key != tribes::KEY).filter_map(|o| s.options.iter().find(|v| v.0 == o.key && v.1 != self.usual_rule(p, o, Some(s.rules()))));
        let allowed = Some(tribes::allowed(&s.options)).filter(|all| s.chooses_tribes() && *all != tribes::OWN);
        own.cloned().chain(allowed.map(|all| (tribes::KEY.to_owned(), all))).collect()
    }

    /// What this preset means for a match here: who has guests wants to see them at the table,
    /// whatever it says. In some games much of it is decided for everybody.
    pub(crate) fn usual_rule(&self, p: &Preset, o: &Opt, game: Option<GameId>) -> i32 {
        // (each match begins with the tribes of Settlers IV, whatever a preset says)
        if o.key == tribes::KEY {
            return tribes::OWN;
        }
        let value = |key: &str| self.world.options.iter().find(|o| o.key == key).map_or(0, |o| p.value(o));
        match game.and_then(|g| wusel_options::decided(&o.key, g.into(), p.base, value)) {
            Some(v) => v,
            _ if self.left_out(o) => 0,
            _ if o.key == "more_tribes" && self.world.has_guests() => 1,
            _ => p.value(o),
        }
    }

    /// Whose rules the match has that is being arranged.
    pub(crate) fn game_of_match(&self) -> Option<GameId> {
        self.world.setup.as_ref().map(|s| s.rules())
    }

    /// The match on the page of a free game; `None`: there is none of our own.
    pub(crate) fn plan_now(&self) -> Option<Plan> {
        let at = &self.at.free;
        // (a savegame that is hosted has a setup, too, and so has a replay)
        let s = self.world.setup.as_ref().filter(|s| self.world.host() && !s.campaign && s.show.is_none() && !at.testing && s.map == at.on.map)?;
        Some(Plan {
            setup: Some(s.to_keep()),
            path: at.on.path.clone(),
            file: at.on.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            recipe: at.on.recipe.clone(),
            preset: self.rules_preset().map(|p| p.id.clone()).unwrap_or_default(),
            apart: at.rules.like.is_some(),
            own: self.own_rules(s).into_iter().chain(self.chosen_peace(s)).collect(),
            drawn: self.areas_drawn(),
            goods_chosen: Some(at.goods.chosen),
            filled: Some(at.filled),
            bonus_chosen: true,
            by_hand: at.by_hand.clone(),
            door: self.world.lobby.door,
            ..Plan::default()
        })
    }

    /// The pages as they are now, for the next time.
    fn memory(&self) -> Memory {
        let mut m = self.world.memory.clone();
        let at = &self.at;
        // (while a map is opened there is nothing new to say about the match)
        if at.free.recall.is_none() && at.free.waiting.is_none()
            && let Some(mut p) = self.plan_now()
        {
            if at.free.begun {
                // (the host allows tribes for one match)
                p.own.remove(tribes::KEY);
                p.setup.iter_mut().for_each(|s| s.tribes_anew());
            }
            m.now = Some(p);
        }
        let g = &at.generator;
        if !g.recipe.seed.is_empty() {
            m.random = Random { recipe: Some(g.recipe.clone()), group: g.group, locks: g.locks.clone(), beginning: BEGINNING, ..m.random };
        }
        if let Some(key @ MapKey::S4(_)) = at.keyed.key.or(at.keyed.other).filter(|_| self.world.only == Some(GameId::S4)) {
            (m.random.key, m.random.wish) = (Some(key.to_string()), at.keyed.wish.clone());
        }
        if at.editor.touched {
            m.new_map = Some(self.new_map_now());
        }
        m.computer.clone_from(at.free.all_before.as_ref().unwrap_or(&at.free.all));
        (m.table, m.quiet) = (at.statistics.group, at.quiet);
        m.report.clone_from(&at.report.along);
        for kind in LISTS {
            self.keep_list(&mut m, kind, self.list_left(kind));
        }
        self.keep_list(&mut m, "presets", self.presets_left());
        m
    }

    fn keep_list(&self, m: &mut Memory, kind: &str, left: Left) {
        if left == Left::default() {
            m.lists.remove(kind);
        } else {
            m.lists.insert(kind.into(), left);
        }
    }

    /// The names of the filters of a page and what is chosen.
    fn filters_mut(&mut self, kind: &str) -> Vec<(&'static str, usize, &mut usize)> {
        use crate::pages::{library, maps};
        match kind {
            "maps" => {
                let m = &mut self.at.maps;
                let all = maps::FILTERS.iter().chain(&maps::OF_FOUR).zip(m.filter.iter_mut().chain(&mut m.of_four));
                all.map(|(f, at)| (f.0, f.1, at)).collect()
            }
            "library" => library::FILTERS.iter().zip(&mut self.at.library.filter).map(|(f, at)| (f.0, f.1, at)).collect(),
            _ => Vec::new(),
        }
    }

    fn list_left(&self, kind: &str) -> Left {
        use crate::pages::{library, maps};
        let at = &self.at;
        let chosen = |names: &[(&str, usize)], at: &[usize]| names.iter().zip(at).filter(|(_, at)| **at > 0).map(|(f, at)| (f.0.to_string(), *at)).collect();
        let (game, filters) = match kind {
            "campaigns" => (&at.campaigns.game, BTreeMap::new()),
            "maps" => {
                let mut all: BTreeMap<String, usize> = chosen(&maps::FILTERS, &at.maps.filter);
                all.append(&mut chosen(&maps::OF_FOUR, &at.maps.of_four));
                (&at.maps.list.game, all)
            }
            "library" => (&at.library.list.game, chosen(&library::FILTERS, &at.library.filter)),
            "saves" => (&at.saves.game, BTreeMap::new()),
            "replays" => (&at.replays.game, BTreeMap::new()),
            "numbers" => (&at.numbers.list.game, chosen(&[("show", 0)], &[at.numbers.show])),
            "chains" => (&at.chains.list.game, BTreeMap::new()),
            "book" => (&at.book.list.game, BTreeMap::new()),
            _ => (&at.online.rooms.game, chosen(&[("tab", 2)], &[at.online.tab])),
        };
        Left { game: game.clone(), filters, ..Left::default() }
    }

    fn presets_left(&self) -> Left {
        let s = &self.at.presets.shown;
        let which = if s.which == Which::Deleted { Which::All } else { s.which };
        let all = [("which", which as usize), ("order", s.order), ("base", s.base)];
        Left { game: s.game.clone(), group: s.group.clone(), filters: all.into_iter().filter(|f| f.1 > 0).map(|(k, n)| (k.into(), n)).collect() }
    }

    /// Somebody did something: it may be worth remembering.
    pub(crate) fn touch(&mut self, what: &What) {
        match what {
            What::Focus => self.holds = false,
            // (whoever pulls something passes many values on the way)
            What::Slide(_) | What::Text(_) => (self.touched, self.holds) = (true, true),
            _ => (self.touched, self.holds) = (true, false),
        }
    }

    pub(crate) fn remember(&mut self) {
        if !self.touched || self.holds {
            return;
        }
        self.touched = false;
        let m = self.memory();
        if m != self.sent {
            (self.world.memory, self.sent) = (m.clone(), m.clone());
            self.out(Out::Remember(Box::new(m)));
        }
    }

    // ---- as it was ----

    /// Before anybody has touched anything.
    pub(crate) fn recall_pages(&mut self) {
        let m = self.world.memory.clone();
        (self.at.free.all, self.at.statistics.group, self.at.quiet) = (m.computer, m.table, m.quiet);
        self.at.report.along = m.report;
        self.at.keyed.wish = Wish { goods: 3, ..m.random.wish };
        self.at.generator.group = m.random.group;
        self.at.generator.locks = m.random.locks;
        if let Some(n) = &m.new_map {
            self.new_map_like(n);
        }
        for (kind, left) in &m.lists {
            let filter = |name: &str| left.filters.get(name).copied().unwrap_or(0);
            for (name, count, at) in self.filters_mut(kind) {
                *at = filter(name).min(count - 1);
            }
            match kind.as_str() {
                "presets" => {
                    let s = &mut self.at.presets.shown;
                    s.which = Which::of(filter("which"));
                    (s.order, s.base) = (filter("order").min(2), filter("base").min(3));
                    (s.game, s.group) = (left.game.clone(), left.group.clone());
                }
                "online" => {
                    self.at.online.tab = filter("tab").min(1);
                    self.at.online.rooms.game.clone_from(&left.game);
                }
                "numbers" => {
                    // (at first there was only one thing to choose, with a name of its own)
                    self.at.numbers.show = filter("show").max(filter("changed").min(1)).min(numbers::SHOWN - 1);
                    self.at.numbers.list.game.clone_from(&left.game);
                }
                kind if LISTS.contains(&kind) => {
                    if let Some(l) = self.at.list(kind) {
                        l.game.clone_from(&left.game);
                    }
                }
                _ => {}
            }
        }
    }

    /// A list of the last time may be about a game of which there is nothing any more.
    pub(crate) fn mend_lists(&mut self) {
        let w = &self.world;
        let at = &mut self.at;
        let mend = |l: &mut String, there: &dyn Fn(&str) -> bool| {
            if !l.is_empty() && !there(l) {
                l.clear();
            }
        };
        mend(&mut at.campaigns.game, &|t| w.campaigns.is_empty() || w.campaigns.iter().any(|c| c.source == t));
        mend(&mut at.maps.list.game, &|t| !w.maps_done || w.maps.iter().any(|m| m.source == t));
        mend(&mut at.library.list.game, &|t| w.library.is_empty() || w.library.iter().any(|i| i.tag == t));
        mend(&mut at.saves.game, &|t| w.saves.iter().any(|s| s.games.iter().any(|g| tag(*g) == t)));
        mend(&mut at.replays.game, &|t| w.replays.iter().any(|r| r.games.iter().any(|g| tag(*g) == t)));
        mend(&mut at.presets.shown.game, &|t| w.installed(t));
        mend(&mut at.presets.shown.group, &|g| w.presets.iter().any(|p| p.mark.groups.iter().any(|x| x == g)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_not_understood_costs_nothing_else() {
        let m = Memory {
            random: Random { recipe: Some(Recipe { seed: "otter".into(), values: [("size".to_string(), Setting::Number(256))].into(), ..Recipe::default() }), group: 2, ..Random::default() },
            new_map: Some(NewMap { game: "s2".into(), width: 64, height: 96, players: 3, ground: "desert".into() }),
            stars: ["/maps/a.map".to_string()].into(),
            table: 4,
            ..Memory::default()
        };
        let mut v = m.to_json();
        assert_eq!(Memory::read(&v), m);
        v["new_map"]["players"] = json!("seven");
        v["random"]["group"] = json!({ "name": "land" });
        v["tomorrow"] = json!([1, 2, 3]);
        let read = Memory::read(&v);
        assert_eq!((read.new_map, read.random.group, read.random.recipe, read.table), (None, 0, m.random.recipe, 4));
        assert_eq!(Memory::read(&Value::Null), Memory::default());
    }

    #[test]
    fn a_plan_without_anything_to_play_is_none() {
        assert_eq!(Plan::read(&json!({ "name": "Friday" })), None);
        assert_eq!(Plan::read(&json!({ "name": "Friday", "setup": { "places": 3 } })), None);
        let p = Plan { name: "Friday".into(), recipe: Some(Recipe::default()), door: Door::Lan, ..Plan::default() };
        assert_eq!(Plan::read(&p.to_json()), Some(p));
    }
}
