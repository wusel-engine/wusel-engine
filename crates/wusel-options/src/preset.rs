// SPDX-License-Identifier: GPL-3.0-or-later

//! Presets: a value for every option, changed numbers of buildings and units,
//! a name.

use crate::text::Kept;
use crate::{Changes, Game, OPTIONS, Opt, Scope, find};
use std::collections::{BTreeMap, BTreeSet};

/// The built-in presets, by the name files, savegames and other releases know them by, for ever. Players
/// read other names: the second is called Original and the third Wusel. The first, exactly the original, is
/// a switch among the settings ([`by_name`] knows all of them).
pub const BUILTIN: [&str; 3] = ["vanilla", "vanilla-plus", "recommended"];
pub const VANILLA: usize = 0;
pub const VANILLA_PLUS: usize = 1;
pub const RECOMMENDED: usize = 2;
/// What settings mean that say nothing about a preset: they are older than the presets.
pub const DEFAULT: &str = BUILTIN[RECOMMENDED];
/// The preset of a new installation: the newest UBO, which is Wusel with that balance for The Settlers IV.
pub const FIRST: &str = "ubo";

/// Characters of a preset's name and of its author's.
const NAME: usize = 32;
/// Characters of a description.
const DESCRIPTION: usize = 500;

/// A preset: built in (`custom` false) or the player's own.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    /// Its name as a file, or of a built-in one.
    pub id: String,
    /// The player's name for it; empty for built-in ones (the client has their
    /// names in every language).
    pub name: String,
    pub description: String,
    /// Only if somebody wants to be named: it goes along when the preset is
    /// shared.
    pub author: String,
    pub custom: bool,
    /// The built-in preset it was made from (a number of [`BUILTIN`]).
    pub base: usize,
    /// By key. What is not there is as in `base`.
    pub values: BTreeMap<String, i32>,
    /// By the name of the game, so that those of unknown games stay.
    pub(crate) numbers: BTreeMap<String, Changes>,
    /// What this version could not read, to write it again.
    pub(crate) kept: Kept,
}

/// Something that differs between two presets.
#[derive(Clone, Copy)]
pub enum Difference<'a> {
    Option { option: &'static Opt, here: i32, there: i32 },
    /// A number of a building or unit, by the names of the game and the number;
    /// `None`: the original.
    Number { game: &'a str, name: &'a str, here: Option<i32>, there: Option<i32> },
}

/// Before the name of the built-in one: `changed-vanilla`.
const WORKING: &str = "changed-";

/// One of [`BUILTIN`], or one with a balance ([`crate::balances`]).
pub fn is_built_in(id: &str) -> bool {
    BUILTIN.contains(&id) || crate::balances::of(id).is_some()
}

/// The id of what people make of a built-in preset by changing something, until they give it a name:
/// there is one for each, used again and again.
pub fn working_id(built_in: &str) -> String {
    format!("{WORKING}{built_in}")
}

/// The id of the built-in preset if this is one of those.
pub fn working(id: &str) -> Option<&str> {
    id.strip_prefix(WORKING).filter(|b| is_built_in(b))
}

/// What the first start called the preset it made for whoever wanted the original games (up to 0.5: now
/// that is Vanilla), in every language: it is kept in the language of that day.
pub const ORIGINALS: [&str; 7] = ["The original ones", "Die originalen", "Celles d’origine", "Las originales", "Оригинальные", "原版界面", "Oryginalne"];

/// Whether the first start has named a preset so, and what stands behind that name: nothing, or a
/// space and a number.
pub fn originals(name: &str) -> Option<&str> {
    let end = |rest: &&str| rest.is_empty() || rest.strip_prefix(' ').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    ORIGINALS.iter().find_map(|o| name.strip_prefix(o)).filter(end)
}

/// On which of [`BUILTIN`] the preset with this id is built, if that can be read from it.
pub fn base_of(id: &str) -> Option<usize> {
    let id = working(id).or_else(|| former(id)).unwrap_or(id);
    BUILTIN.iter().position(|b| *b == id).or_else(|| crate::balances::of(id).map(|_| RECOMMENDED))
}

/// One of [`BUILTIN`] by its name for files or by the one players read, in English: for texts and settings
/// that somebody writes by hand. Wusel was called Modern until 0.5, and
/// Original was called Classic.
pub fn by_name(name: &str) -> Option<usize> {
    let shown = ["strict-vanilla", "original", "wusel"];
    let name = match name.trim().to_ascii_lowercase().as_str() {
        "modern" => shown[RECOMMENDED],
        "classic" => shown[VANILLA_PLUS],
        _ => name,
    };
    BUILTIN.iter().position(|b| *b == name).or_else(|| shown.iter().position(|b| b.eq_ignore_ascii_case(name.trim())))
}

static NO_CHANGES: Changes = Changes(BTreeMap::new());

/// Of which built-in one a deleted preset was the changed version: its id is the one it had, a dash
/// and a number.
pub fn former(id: &str) -> Option<&str> {
    let (was, _) = id.rsplit_once('-').filter(|_| working(id).is_none())?;
    working(was)
}

impl Preset {
    pub fn builtin(i: usize) -> Preset {
        let i = i.min(RECOMMENDED);
        Preset { id: BUILTIN[i].into(), custom: false, ..Preset::own("", i) }
    }

    pub fn by_id(id: &str) -> Option<Preset> {
        BUILTIN.iter().position(|b| *b == id).map(Preset::builtin).or_else(|| crate::balances::preset(id))
    }

    /// A new one that begins like a built-in one. [`crate::Store::add`] gives it
    /// its file.
    pub fn own(name: &str, base: usize) -> Preset {
        Preset {
            id: String::new(),
            name: clean_name(name),
            description: String::new(),
            author: String::new(),
            custom: true,
            base: base.min(RECOMMENDED),
            values: BTreeMap::new(),
            numbers: BTreeMap::new(),
            kept: Kept::default(),
        }
    }

    /// The value of an option ([`Scope::Global`] ones are not in presets).
    pub fn value(&self, o: &Opt) -> i32 {
        match self.values.get(o.key) {
            Some(&v) if self.custom => o.clean(v),
            _ => o.presets[self.base.min(RECOMMENDED)],
        }
    }

    pub fn set(&mut self, o: &Opt, v: i32) {
        if o.in_presets() {
            self.values.insert(o.key.into(), o.clean(v));
            self.kept.values.remove(o.key);
        }
    }

    /// The changed numbers of buildings and units of a game, for the beginning
    /// of a match.
    pub fn numbers(&self, game: Game) -> &Changes {
        self.numbers.get(game.name()).unwrap_or(&NO_CHANGES)
    }

    pub fn set_numbers(&mut self, game: Game, changes: Changes) {
        if changes.is_empty() {
            self.numbers.remove(game.name());
        } else {
            self.numbers.insert(game.name().into(), changes);
        }
    }

    /// The changed numbers of all games by their names, also of games this version does not know.
    pub fn all_numbers(&self) -> &BTreeMap<String, Changes> {
        &self.numbers
    }

    pub fn set_all_numbers(&mut self, all: impl IntoIterator<Item = (String, Changes)>) {
        self.numbers = all.into_iter().filter(|(_, c)| !c.is_empty()).collect();
    }

    /// The options every player of a match shares, for a match of these games:
    /// what a host sends and the rules begin with.
    pub fn rules(&self, games: &[Game]) -> Vec<(String, i32)> {
        rules_for(games).map(|o| (o.key.into(), self.rule(o, games))).collect()
    }

    /// What a rule is in a new match of these games, its own first: as this preset has it, or as it was decided for all
    /// ([`crate::decided`]).
    fn rule(&self, o: &Opt, games: &[Game]) -> i32 {
        let value = |key: &str| find(key).map_or(0, |o| self.value(o));
        let decided = games.first().and_then(|g| crate::decided(o.key, *g, self.base, value));
        o.in_games(decided.unwrap_or_else(|| self.value(o)), games)
    }

    /// Everything that is not the same in `other`, options first. (Not what is no matter of presets.)
    pub fn differences<'a>(&'a self, other: &'a Preset) -> Vec<Difference<'a>> {
        let mut all: Vec<Difference> = OPTIONS
            .iter()
            .filter(|o| o.in_presets() && !o.personal && self.value(o) != other.value(o))
            .map(|option| Difference::Option { option, here: self.value(option), there: other.value(option) })
            .collect();
        for game in self.numbers.keys().chain(other.numbers.keys()).collect::<BTreeSet<_>>() {
            let of = |p: &'a Preset| p.numbers.get(game).unwrap_or(&NO_CHANGES);
            let (a, b) = (of(self), of(other));
            for name in a.0.keys().chain(b.0.keys()).collect::<BTreeSet<_>>() {
                let (here, there) = (a.0.get(name).copied(), b.0.get(name).copied());
                if here != there {
                    all.push(Difference::Number { game, name, here, there });
                }
            }
        }
        all
    }

    /// The built-in one it was made from, as far as it knows.
    pub fn origin(&self) -> Preset {
        working(&self.id).and_then(Preset::by_id).unwrap_or_else(|| Preset::builtin(self.base))
    }

    /// The same as the built-in one it was made from.
    pub fn is_unchanged(&self) -> bool {
        self.kept == Kept::default() && self.differences(&self.origin()).is_empty()
    }

    /// Is a match of these games the same with the rules of `other`? With a
    /// built-in one: "is this still Original?"
    pub fn has_rules_of(&self, other: &Preset, games: &[Game]) -> bool {
        rules_for(games).all(|o| self.rule(o, games) == other.rule(o, games)) && games.iter().all(|&g| self.numbers(g) == other.numbers(g))
    }
}

fn rules_for(games: &[Game]) -> impl Iterator<Item = &'static Opt> {
    OPTIONS.iter().filter(move |o| o.scope == Scope::Rule && o.fits(games))
}

/// A preset's name as typed: printable, not too long.
pub fn clean_name(s: &str) -> String {
    cut(s.chars().filter(|c| !c.is_control()), NAME)
}

/// The same for a description, which may have several lines.
pub fn clean_description(s: &str) -> String {
    cut(s.chars().filter(|c| *c == '\n' || !c.is_control()), DESCRIPTION)
}

fn cut(chars: impl Iterator<Item = char>, most: usize) -> String {
    chars.take(most).collect::<String>().trim().to_string()
}
