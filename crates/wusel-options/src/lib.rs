// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything the engine does beyond the original games sits behind an option;
//! a preset holds a value for each of them, and the changed numbers of
//! buildings and units.
//!
//! | module | what |
//! |---|---|
//! | [`table`] | every option: what it is, for which games, its values in the built-in presets |
//! | [`preset`] | presets, built in or a player's own, and what differs between two |
//! | [`text`] | presets as files and as a line of text for a chat, with a report of what could not be read |
//! | [`store`] | the player's presets in a folder, and those deleted lately |
//! | [`tribes`] | whom people may play in Settlers IV |
//! | [`mark`] | stars, groups, when it was used, and the few that arrows go through |
//!
//! This crate only describes. The rules of the games do not know it, and it does
//! not know them: `wusel_match::options` turns values into the types of the
//! rules, the client asks for the values, shows them and keeps the active preset.
//!
//! # Values
//!
//! A value is a number, and **0 is always "as in the original"**, so the preset
//! Vanilla is all zeros. An amount whose original is not 0 is stored as itself
//! (a range of 9 fields is 9), and as 0 when it is the original.
//!
//! In files and texts, choices are words, not numbers ([`Kind::Choice`]).
//!
//! # What must never change
//!
//! People keep presets and their codes for years. The key of an option, the word
//! of a choice and the meaning of both stay. If a key has to change, the former
//! one goes into [`Opt::old`]; if a meaning changes, it is a new option. A switch that has become a value
//! of a choice stands in `table::BECAME`, and [`renew_rules`] knows it.
//!
//! ```
//! use wusel_options::{Game, Preset, find, text};
//!
//! let mut mine = Preset::own("My rules", 1); // made from Original
//! mine.set(find("cheap_weapons").unwrap(), 1);
//! let line = mine.to_text("0.3.700");
//!
//! let (theirs, report) = text::from_text(&format!("try this: {line}")).unwrap();
//! assert_eq!(theirs.value(find("cheap_weapons").unwrap()), 1);
//! assert!(report.unknown.is_empty() && report.missing.is_empty());
//! assert!(!theirs.has_rules_of(&Preset::builtin(1), &[Game::S2]));
//! assert!(theirs.has_rules_of(&Preset::builtin(1), &[Game::S4]));
//! ```

pub mod balances;
pub mod mark;
pub mod preset;
pub mod store;
pub mod table;
pub mod text;
pub mod tribes;

pub use preset::{BUILTIN, DEFAULT, Difference, FIRST, Preset, ORIGINALS, RECOMMENDED, VANILLA, VANILLA_PLUS, base_of, by_name, clean_name, former, is_built_in, originals, working, working_id};
pub use mark::{Mark, clean_group, in_order, short_list};
pub use store::Store;
use table::{ROWS, WAS, WITH};
pub use table::{ANEW, APART, BECAME, BESIDE, DECIDED, EXPERIMENTAL, GENERAL, GROUPS, Group, MATCH, OPTIONS, QUIET, SCREEN, SETTLED, SOUGHT, SOUND, STEERING, TOGETHER, TOPICS, WAITING, of_game, shared};
pub use text::Report;
pub use wusel_stats::{Changes, Stat, Unit};

use std::collections::HashMap;
use std::sync::OnceLock;

/// What an option or a changed number belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Game {
    S1,
    S2,
    S3,
    S4,
    /// The tribes of Widelands: an add-on to Settlers II with rules of its own.
    Widelands,
}

impl Game {
    pub const ALL: [Game; 5] = [Game::S1, Game::S2, Game::S3, Game::S4, Game::Widelands];

    /// The name in files and texts, for ever.
    pub fn name(self) -> &'static str {
        match self {
            Game::S1 => "s1",
            Game::S2 => "s2",
            Game::S3 => "s3",
            Game::S4 => "s4",
            Game::Widelands => "widelands",
        }
    }

    pub fn from_name(name: &str) -> Option<Game> {
        Game::ALL.into_iter().find(|g| g.name() == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    /// The machine's settings, outside the presets.
    General,
    Display,
    Interface,
    Gameplay,
    Economy,
    Military,
    Multiplayer,
    Advanced,
}

/// In the order of the settings screen.
pub const CATEGORIES: [Category; 8] = [
    Category::General,
    Category::Display,
    Category::Interface,
    Category::Gameplay,
    Category::Economy,
    Category::Military,
    Category::Multiplayer,
    Category::Advanced,
];

impl Category {
    /// Text key of its name; `<key>-desc` is its description.
    pub fn key(self) -> &'static str {
        match self {
            Category::General => "optcat-general",
            Category::Display => "optcat-display",
            Category::Interface => "optcat-interface",
            Category::Gameplay => "optcat-gameplay",
            Category::Economy => "optcat-economy",
            Category::Military => "optcat-military",
            Category::Multiplayer => "optcat-multiplayer",
            Category::Advanced => "optcat-advanced",
        }
    }
}

/// Whose value counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// A setting of the machine (language, volumes, updates). No preset changes
    /// it.
    Global,
    /// Changes only what this player sees and does: in a network game every
    /// player keeps their own value.
    Local,
    /// Must be the same for every player, because it changes the game or would
    /// give one player an edge: in a network game the host's value counts.
    Rule,
}

/// One of the values of a choice: its word in files and texts, for ever, and
/// the text key of its name.
pub type Word = (&'static str, &'static str);

/// A number of something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Amount {
    /// What the value 0 stands for.
    pub original: i32,
    pub min: i32,
    pub max: i32,
    /// How far one press of a button goes; everything in between is valid too.
    pub step: i32,
    pub unit: Unit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Switch,
    /// One of these; the first is the original.
    Choice(&'static [Word]),
    Amount(Amount),
    /// 0 to 10, shown as tens of percent. For settings of the machine only.
    Volume,
    /// A list that only the client knows, such as languages. For settings of the machine only.
    Listed,
}

pub struct Opt {
    /// Its name in files, texts and reports, for ever. `opt-<key>` and
    /// `opt-<key>-desc` are the text keys of its name and description, those of
    /// [`table::APART`] by the key they share.
    pub key: &'static str,
    /// Former keys.
    pub old: &'static [&'static str],
    pub cat: Category,
    pub scope: Scope,
    pub kind: Kind,
    /// Where it does something. The same idea in two games is one option.
    pub games: &'static [Game],
    /// Values of the built-in presets ([`BUILTIN`]); unused for
    /// [`Scope::Global`].
    pub presets: [i32; 3],
    /// It belongs to the screen, or to whoever sits before it, not to how somebody wants to play: what
    /// a player has chosen stays with every preset, and choosing it makes none their own. Presets hold
    /// a value all the same, for those who have not chosen yet.
    pub personal: bool,
}

impl Opt {
    pub fn name_key(&self) -> String {
        format!("opt-{}", shared(self.key).replace('_', "-"))
    }

    pub fn desc_key(&self) -> String {
        format!("{}-desc", self.name_key())
    }

    /// Part of presets.
    pub fn in_presets(&self) -> bool {
        self.scope != Scope::Global
    }

    /// Does something in one of these games. (No games at all: nothing is
    /// known, so everything fits.)
    pub fn fits(&self, games: &[Game]) -> bool {
        games.is_empty() || self.games.iter().any(|g| games.contains(g))
    }

    /// The nearest value there is.
    pub fn clean(&self, v: i32) -> i32 {
        match self.kind {
            Kind::Switch => v.clamp(0, 1),
            Kind::Choice(words) => v.clamp(0, words.len() as i32 - 1),
            Kind::Volume => v.clamp(0, 100),
            Kind::Listed => v.max(0),
            Kind::Amount(a) if v == 0 || v.clamp(a.min, a.max) == a.original => 0,
            Kind::Amount(a) => v.clamp(a.min, a.max),
        }
    }

    /// The values of a choice as people see them, one after the other: those that one of these games has
    /// (no games: all).
    pub fn row(&self, games: &[Game]) -> Vec<i32> {
        let Kind::Choice(words) = self.kind else { return Vec::new() };
        match ROWS.iter().find(|r| r.0 == self.key) {
            Some((_, row)) => row.iter().filter(|(_, of)| of.is_empty() || games.is_empty() || games.iter().any(|g| of.contains(g))).map(|v| v.0).collect(),
            None => (0..words.len() as i32).collect(),
        }
    }

    /// The games that have this value, if not all of the option's have it.
    pub fn only(&self, v: i32) -> &'static [Game] {
        let row = ROWS.iter().find(|r| r.0 == self.key).map_or(&[][..], |r| r.1);
        row.iter().find(|r| r.0 == v).map_or(&[][..], |r| r.1)
    }

    /// What a value comes to in a match of these games: one that none of them has is as in the original.
    pub fn in_games(&self, v: i32, games: &[Game]) -> i32 {
        let of = self.only(v);
        if of.is_empty() || games.is_empty() || games.iter().any(|g| of.contains(g)) { v } else { 0 }
    }

    /// The value after `v`, or before it (`dir` < 0), round and round.
    pub fn step(&self, v: i32, dir: i32) -> i32 {
        let turn = |n: i32| (self.clean(v) + dir.signum()).rem_euclid(n);
        match self.kind {
            Kind::Switch => turn(2),
            Kind::Choice(_) => {
                let row = self.row(&[]);
                let at = row.iter().position(|x| *x == self.clean(v)).unwrap_or(0) as i32;
                row[(at + dir.signum()).rem_euclid(row.len() as i32) as usize]
            }
            // (a button that goes through them: in tens)
            Kind::Volume => (self.clean(v).div_euclid(10) + dir.signum()).rem_euclid(11) * 10,
            Kind::Listed => (v + dir.signum()).max(0),
            Kind::Amount(a) => {
                let now = if self.clean(v) == 0 { a.original } else { self.clean(v) };
                let next = if dir < 0 { (now - 1).div_euclid(a.step) * a.step } else { (now.div_euclid(a.step) + 1) * a.step };
                self.clean(if next > a.max {
                    if now < a.max { a.max } else { a.min }
                } else if next < a.min {
                    if now > a.min { a.min } else { a.max }
                } else {
                    next
                })
            }
        }
    }
}

/// The option with this key, or that had it once.
pub fn find(key: &str) -> Option<&'static Opt> {
    find_in(OPTIONS, key)
}

pub(crate) fn find_in(table: &'static [Opt], key: &str) -> Option<&'static Opt> {
    if std::ptr::eq(table, OPTIONS) {
        // (asked for every line of thousands of files, and in every frame)
        static PLACES: OnceLock<HashMap<&str, &Opt>> = OnceLock::new();
        let all = || OPTIONS.iter().flat_map(|o| o.old.iter().map(move |key| (*key, o))).chain(OPTIONS.iter().map(|o| (o.key, o)));
        return PLACES.get_or_init(|| all().collect()).get(key).copied();
    }
    table.iter().find(|o| o.key == key).or_else(|| table.iter().find(|o| o.old.contains(&key)))
}

/// The options that do something in one of `games` (none given: all of them),
/// of one category or of all.
pub fn list(games: &[Game], cat: Option<Category>) -> impl Iterator<Item = &'static Opt> {
    OPTIONS.iter().filter(move |o| o.fits(games) && cat.is_none_or(|c| o.cat == c))
}

/// The options for `games` whose name, description or key contains every word of
/// `query`, whatever the case; some have more words people look for them with (`opt-…-words`).
/// `text` gives the texts for a key.
pub fn search(query: &str, games: &[Game], text: impl Fn(&str) -> String) -> Vec<&'static Opt> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let hit = |o: &&Opt| {
        let more = text(&format!("{}-words", o.name_key()));
        let all = format!("{} {} {} {more}", text(&o.name_key()), text(&o.desc_key()), o.key).to_lowercase();
        words.iter().all(|w| all.contains(w.as_str()))
    };
    list(games, None).filter(hit).collect()
}

/// What an option is in every new match of `game`, whatever a preset says ([`DECIDED`], [`ANEW`]); `None`: what the preset says.
/// `base`: the built-in preset it was made from, `value`: what it has for another option.
pub fn decided(key: &str, game: Game, base: usize, value: impl Fn(&str) -> i32) -> Option<i32> {
    if ANEW.contains(&key) {
        return Some(0);
    }
    if base == VANILLA {
        return None;
    }
    if let Some((.., (other, at))) = WITH.iter().find(|w| w.0 == game && w.1 == key) {
        return Some((value(other) == *at).into());
    }
    decided_rules(game).iter().find(|d| d.0 == key).map(|d| d.1)
}

fn decided_rules(game: Game) -> &'static [(&'static str, i32)] {
    DECIDED.iter().find(|d| d.0 == game).map_or(&[][..], |d| d.1)
}

/// The rules of a match that begins now: what only goes with another option of this game goes with it as it is in the end,
/// whatever was chosen in the meantime.
pub fn settle(rules: &mut Vec<(String, i32)>, game: Game) {
    for (_, key, (other, at)) in WITH.iter().filter(|w| w.0 == game) {
        let v = (value_in(rules, other) == *at).into();
        match rules.iter_mut().find(|r| r.0 == *key) {
            Some(r) => r.1 = v,
            None => rules.push((key.to_string(), v)),
        }
    }
}

/// Nobody is asked for it in this game ([`decided`]).
pub fn is_decided(key: &str, game: Game) -> bool {
    WITH.iter().any(|w| w.0 == game && w.1 == key) || decided_rules(game).iter().any(|d| d.0 == key)
}

/// In this game only whoever searches for it finds it ([`SOUGHT`]).
pub fn is_sought(key: &str, game: Game) -> bool {
    SOUGHT.iter().any(|s| s.0 == game && s.1.contains(&key))
}

/// A match of a release that knows what is decided: it has one of the rules that came with it ([`WAS`]). The others say
/// nothing: in a mission nobody has agreed on anything, and it is as new.
fn is_of_today(rules: &[(String, i32)], game: Game) -> bool {
    rules.iter().any(|r| r.1 != 0 && was(&r.0, game) == Some([0; 3]))
}

/// What the presets of the releases before said ([`WAS`]); `None`: the same as now.
fn was(key: &str, game: Game) -> Option<[i32; 3]> {
    WAS.iter().find(|w| w.0 == game).and_then(|w| w.1.iter().find(|w| w.0 == key)).map(|w| w.1)
}

/// The built-in preset that these rules of a match are most like, Wusel before the others, and how many
/// of them are different. What is only [`BESIDE`] them says nothing about it.
pub fn most_like(rules: &[(String, i32)], game: Game) -> (usize, usize) {
    // (an older match is compared with what the presets said then)
    let today = is_of_today(rules, game);
    let differs = |(key, v): &(String, i32), base: usize| {
        let Some(o) = find(key).filter(|o| o.scope == Scope::Rule && o.fits(&[game]) && !BESIDE.contains(&o.key)) else { return false };
        let means = |v: i32| match o.kind {
            Kind::Amount(a) if v == 0 => a.original,
            _ => o.in_games(v, &[game]),
        };
        let usual = match today {
            true => decided(o.key, game, base, |k| find(k).map_or(0, |o| o.presets[base])),
            false => was(o.key, game).map(|w| w[base]),
        };
        // (what is still being tried out is not there unless somebody asks for it)
        means(*v) != means(usual.unwrap_or(o.presets[base])) && !(*v == 0 && EXPERIMENTAL.contains(&o.key))
    };
    let odd = |base: usize| (base, rules.iter().filter(|r| differs(r, base)).count());
    [RECOMMENDED, VANILLA_PLUS, VANILLA].map(odd).into_iter().min_by_key(|x| x.1).unwrap_or((RECOMMENDED, 0))
}

/// The value of an option in the rules of a match (key, value). What they do
/// not mention is as in the original: whoever wrote them did not know it.
pub fn value_in(rules: &[(String, i32)], key: &str) -> i32 {
    let Some(o) = find(key) else {
        debug_assert!(false, "unknown option {key}");
        return 0;
    };
    let v = rules.iter().find(|(k, _)| k == o.key || o.old.contains(&k.as_str())).map_or(0, |(_, v)| o.clean(*v));
    if o.key == tribes::KEY && !rules.iter().any(|(k, _)| k == o.key) {
        return o.clean(tribes::before(rules));
    }
    let was = |b: &&(&str, &str, i32)| v == 0 && b.1 == o.key && rules.iter().any(|(k, on)| k == b.0 && *on != 0);
    BECAME.iter().find(was).map_or(v, |b| b.2)
}

/// The rules of a match (key, value) as another release may have written them, with the options of
/// today: what was a switch of its own is a value of the choice it belongs to.
pub fn renew_rules(rules: &mut Vec<(String, i32)>) {
    for (switch, choice, value) in BECAME {
        let Some(at) = rules.iter().position(|r| r.0 == *switch) else { continue };
        let on = rules.remove(at).1 != 0;
        match rules.iter_mut().find(|r| r.0 == *choice) {
            Some(r) if on && r.1 == 0 => r.1 = *value,
            Some(_) => {}
            None => rules.push((choice.to_string(), if on { *value } else { 0 })),
        }
    }
    tribes::renew(rules);
}
