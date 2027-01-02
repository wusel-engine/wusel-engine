// SPDX-License-Identifier: GPL-3.0-or-later

//! What the tribes make of what, for the page `chains`: under the rules that count for the next
//! match, or under those of the match that runs.

use super::{Home, Read, gather};
use crate::{options, table};
use std::collections::{HashMap, hash_map::Entry};
use std::sync::Arc;
use std::sync::mpsc::channel;
use wusel_catalog::numbers;
use wusel_chains::{Economy, Item};
use wusel_match::setup::{DARK_TRIBE, Tribe};
use wusel_match::stats::Subject;
use wusel_match::{AllChanges, Changes, GameId, Match, Rulebook, files};
use wusel_menu::world::{Chains, Known};
use wusel_portraits::{Style, Worn};

/// A game and what counts in it now: the options and changed numbers of the preset.
type MadeFrom = (GameId, Vec<(String, i32)>, Changes);

/// What the page knows already, or soon.
#[derive(Default)]
pub(super) struct Kitchen {
    made: Vec<MadeFrom>,
}

impl Home {
    /// Somebody wants to see this tribe: all of its game are read, in a thread.
    pub(super) fn cook(&mut self, tribe: Tribe) {
        self.menu.world.chains.dressed = dressed();
        // those of a match are there from the beginning
        if !self.menu.world.chains.tribes.is_empty() {
            return;
        }
        let from: MadeFrom = (tribe.game, options::rules(&[tribe.game]), options::numbers(tribe.game));
        if self.kitchen.made.contains(&from) {
            return;
        }
        self.kitchen.made.retain(|m| m.0 != from.0);
        self.kitchen.made.push(from.clone());
        let (tx, rx) = channel();
        self.reading.push(rx);
        let work = move || _ = tx.send(Read::Economies(all(&from)));
        if let Err(e) = std::thread::Builder::new().name("economies".into()).spawn(work) {
            log::warn!("no thread for the economies: {e}");
        }
    }
}

/// The options that say who shows each tribe of a game, by its number.
fn peoples(game: GameId) -> &'static [&'static str] {
    match game {
        GameId::S1 => &["look_first"],
        GameId::S2 => &["look_romans", "look_vikings", "look_japanese", "look_nubians"],
        GameId::Wl => &["look_barbarians", "look_empire", "look_atlanteans", "look_frisians", "look_amazons"],
        GameId::S3 | GameId::S4 => &[],
    }
}

/// Whose pictures a match of this game has now.
pub(super) fn worn(game: GameId) -> Worn {
    if game == GameId::S4 {
        return Worn::default();
    }
    let [buildings, units, goods, ..] = table::styles(game);
    let guises = (0u8..).zip(peoples(game)).filter_map(|(n, key)| Some((n, table::guise(key)?)));
    Worn { styles: [buildings, units, goods], guises: guises.collect() }
}

/// What the options show with the pictures of other games.
fn dressed() -> Vec<(GameId, Subject, u32)> {
    static STYLES: [(&str, Subject); 3] =
        [("look_buildings", Subject::Building), ("look_settlers", Subject::Unit), ("look_goods", Subject::Good)];
    let of = |game: GameId| {
        let values = STYLES.iter().map(|s| options::look(s.0, game)).chain(peoples(game).iter().map(|key| options::value(key)));
        // (none of them has more than 16 values, and there are at most 8)
        let look = values.fold(0u32, |n, v| (n << 4) | (v as u32 & 15));
        let worn = worn(game);
        let all = STYLES.iter().zip(worn.styles).filter(move |(_, style)| *style != Style::Original || !worn.guises.is_empty());
        all.map(move |((_, subject), _)| (game, *subject, look))
    };
    GameId::ALL.into_iter().flat_map(of).collect()
}

/// Every tribe of a game.
fn all((game, values, changes): &MadeFrom) -> Vec<Known> {
    let mut book = Rulebook::default();
    match game {
        GameId::S4 => {
            let rules = files::folder(*game).map(|f| wusel_game::rules::Rules::load(&f, false));
            book.s4 = rules.and_then(|r| r.inspect_err(|e| log::warn!("no chains of Settlers IV: {e:#}")).ok()).map(Into::into);
        }
        GameId::Wl => {
            let read = files::widelands().inspect_err(|e| log::warn!("no chains of Widelands: {e}"));
            book.wl = read.ok().map(|w| w.data.clone());
        }
        _ => {}
    }
    let changes: AllChanges = [(*game, changes.clone())].into();
    let mut tribes = wusel_chains::tribes(&book);
    tribes.retain(|t| t.game == *game);
    if tribes.is_empty() {
        // say so
        let none = Arc::new(HashMap::new());
        return game.all_tribes().map(|number| Known { tribe: Tribe { game: *game, number }, economy: None, names: none.clone() }).collect();
    }
    let all = tribes.into_iter().map(|t| (t, wusel_chains::economy(&book, values, &changes, t))).collect();
    known(all)
}

/// The tribes of a match under its rules, that of this player first.
pub fn of_match(m: &Match, player: u8) -> Chains {
    nameless(m, player).named()
}

/// The same before anything in them has its name.
pub(super) struct Nameless {
    /// Game by game.
    all: Vec<Vec<(Tribe, Option<Economy>)>>,
    tribes: Vec<Tribe>,
}

/// What of it needs the match itself.
pub(super) fn nameless(m: &Match, player: u8) -> Nameless {
    let tribes = wusel_chains::tribes_in(m, player);
    let of = |g: GameId| -> Vec<_> { tribes.iter().filter(|t| t.game == g).map(|t| (*t, wusel_chains::in_match(m, *t))).collect() };
    Nameless { all: m.games().into_iter().map(of).collect(), tribes }
}

impl Nameless {
    /// In any thread: the names are in the files of the games, and reading those takes some frames.
    pub fn named(self) -> Chains {
        Chains { known: self.all.into_iter().flat_map(known).collect(), tribes: self.tribes, dressed: dressed() }
    }
}

/// One tribe of a match under its rules.
pub fn of_tribe(m: &Match, tribe: Tribe) -> Option<Known> {
    known(vec![(tribe, wusel_chains::in_match(m, tribe))]).pop()
}

/// With the names of everything in them; all of one game.
fn known(all: Vec<(Tribe, Option<Economy>)>) -> Vec<Known> {
    let Some(game) = all.first().map(|a| a.0.game) else { return Vec::new() };
    if game == GameId::S4 {
        // its tribes have words of their own for the same building
        let Some(folder) = files::folder(game) else { return Vec::new() };
        let titles = crate::ui::tables::all_titles(&folder);
        let of = |(tribe, e): (Tribe, Option<Economy>)| {
            let mut names = e.as_ref().map(|e| of_s4(&titles, tribe, e)).unwrap_or_default();
            e.iter().for_each(|e| add_own(&mut names, e));
            Known { tribe, economy: e.map(Into::into), names: names.into() }
        };
        return all.into_iter().map(of).collect();
    }
    // (no house makes soldiers of a higher level: they are promoted)
    let army: Vec<String> = all.iter().flat_map(|a| wusel_match::duel::soldiers(a.0)).map(|s| s.word).collect();
    let names = Arc::new(names(game, all.iter().filter_map(|a| a.1.as_ref()), &army));
    all.into_iter().map(|(tribe, e)| Known { tribe, economy: e.map(Into::into), names: names.clone() }).collect()
}

/// Everything that has a name in an economy.
pub(crate) fn things(e: &Economy) -> impl Iterator<Item = (Subject, &str)> {
    let made = |i: &'_ Item| match i {
        Item::Good(_) => Some(Subject::Good),
        Item::Unit(_) => Some(Subject::Unit),
        _ => None,
    };
    let of = move |i| made(i).zip(match i {
        Item::Good(n) | Item::Unit(n) => Some(n.as_str()),
        _ => None,
    });
    let houses = e.houses.iter().map(|h| (Subject::Building, h.name.as_str()));
    let crew = e.houses.iter().flat_map(|h| &h.crew).map(|w| (Subject::Unit, w.name.as_str()));
    let units = e.houses.iter().flat_map(|h| h.needs().into_iter().chain(h.makes())).filter_map(of);
    houses.chain(crew).chain(units).chain(e.goods().into_iter().map(|g| (Subject::Good, g)))
}

/// What the game calls everything; also `about:building:…`, a few sentences about it.
fn names<'a>(game: GameId, all: impl Iterator<Item = &'a Economy>, army: &'a [String]) -> HashMap<String, String> {
    let mut names = match game {
        GameId::Wl => files::widelands().map(|w| of_widelands(&w.data)).unwrap_or_default(),
        _ => {
            // (the first Settlers has the same things as the second)
            let folders = files::folders(if game == GameId::S1 { GameId::S2 } else { game });
            let things = all.flat_map(things).chain(army.iter().map(|w| (Subject::Unit, w.as_str())));
            return numbers::names(game, things, &folders, gather::language());
        }
    };
    all.for_each(|e| add_own(&mut names, e));
    names
}

/// Our own names for what the game has none for.
fn add_own(names: &mut HashMap<String, String>, e: &Economy) {
    for (subject, of) in things(e) {
        if let Entry::Vacant(e) = names.entry(numbers::key_of(subject, of))
            && let Some(name) = numbers::own_name(subject, of, gather::language())
        {
            e.insert(name);
        }
    }
}

/// What this tribe calls everything. The Dark Tribe's houses have the numbers of others' houses.
fn of_s4(titles: &HashMap<String, Vec<(String, String)>>, tribe: Tribe, e: &Economy) -> HashMap<String, String> {
    let goods = e.goods();
    let has = |good: &str| goods.contains(&good);
    let mut titles: HashMap<String, String> = titles.iter().filter_map(|(key, words)| Some((key.clone(), crate::ui::tables::title_of(words, tribe.number, &has)?))).collect();
    titles.extend(crate::ui::own_titles());
    let dark = (tribe == DARK_TRIBE).then(|| crate::ui::dark_titles(e.house("BUILDING_DARKTEMPLE").is_some()));
    let kind = |name: &str| match name.split('_').next() {
        Some("GOOD") => "good",
        Some("BUILDING") => "building",
        _ => "unit",
    };
    let titles = titles.into_iter().map(|(name, title)| (format!("{}:{name}", kind(&name)), title));
    titles.chain(dark.into_iter().flatten()).collect()
}

fn of_widelands(data: &wusel_formats_wl::model::Data) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut add = |kind: &str, o: &wusel_formats_wl::model::Object| _ = out.insert(format!("{kind}:{}", o.name), o.descname.clone());
    data.buildings.iter().for_each(|b| add("building", &b.object));
    data.wares.iter().for_each(|w| add("good", &w.object));
    data.workers.iter().for_each(|w| add("unit", &w.object));
    for (id, help) in data.tribes.iter().flat_map(|t| &t.buildings) {
        if let Some((_, text)) = help.iter().find(|t| t.0 == "purpose") {
            out.insert(format!("about:building:{}", data.buildings[id.index()].object.name), wusel_play_wl::pages::plain(text));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_menu::book::{self, Part};
    use wusel_menu::world::{Numbers, tag};
    use wusel_portraits::{Portraits, Thing};

    /// In every game that is here. What has no name shows the word of the rules, what has no
    /// picture an empty frame: both would be seen at once.
    #[test]
    fn everything_has_a_name_and_a_picture() {
        let mut portraits = Portraits::default();
        let mut missing = std::collections::BTreeSet::new();
        let numbers = gather::numbers(wusel_catalog::Language::English);
        for game in GameId::ALL.into_iter().filter(|g| files::folder(*g).is_some()) {
            let known = all(&(game, Vec::new(), Changes::default()));
            missing.extend(not_in_the_rules(game, &numbers, &known, &mut portraits));
            for k in known {
                let e = k.economy.expect("its files are here");
                for (subject, of) in things(&e) {
                    if !k.names.contains_key(&numbers::key_of(subject, of)) {
                        missing.insert(format!("{game:?}: no name for {subject:?} {of}"));
                    }
                    let thing = match subject {
                        Subject::Building => Thing::Building(of.into()),
                        Subject::Unit => Thing::Unit(of.into()),
                        _ => Thing::Good(of.into()),
                    };
                    if portraits.find(game, Some(k.tribe.number), &thing).is_none() {
                        missing.insert(format!("{game:?} {}: no picture of {subject:?} {of}", k.tribe.number));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "{} missing:\n{}", missing.len(), missing.into_iter().collect::<Vec<_>>().join("\n"));
    }

    /// What the chapters of this game name and its rules do not have: a line with such a number
    /// would be left out, a building or a picture as well.
    fn not_in_the_rules(game: GameId, numbers: &[Numbers], known: &[Known], portraits: &mut Portraits) -> Vec<String> {
        let mut out = Vec::new();
        let is_number = |name: &str| numbers.iter().filter(|n| n.tag == tag(game)).any(|n| n.stats.iter().any(|s| s.name == name));
        for w in book::words("en").iter().filter(|w| w.id.split_once('.').map(|i| i.0) == Some(tag(game))) {
            let texts = w.parts.iter().flat_map(|p| match *p {
                Part::Text(t) | Part::Head(t) | Part::Point(t) => [t, ""],
                Part::Pair(a, b) => [a, b],
            });
            let unknown = texts.flat_map(book::numbers).filter(|n| !is_number(n));
            out.extend(unknown.map(|n| format!("{}: no number {n}", w.id)));
        }
        let houses = || known.iter().filter_map(|k| k.economy.as_ref()).flat_map(|e| &e.houses);
        for c in book::CHAPTERS.iter().filter(|c| c.tag() == tag(game)) {
            let unknown = c.houses.iter().filter(|h| !houses().any(|x| book::is_house(h, &x.name)));
            out.extend(unknown.map(|h| format!("{}: no building {h}", c.id)));
            let thing = match c.pic.0 {
                Subject::Building => Thing::Building(c.pic.1.into()),
                Subject::Unit => Thing::Unit(c.pic.1.into()),
                _ => Thing::Good(c.pic.1.into()),
            };
            let tribe = known.first().map(|k| k.tribe.number);
            if portraits.find(game, tribe, &thing).is_none() {
                out.push(format!("{}: no picture of {}", c.id, c.pic.1));
            }
        }
        out
    }
}
