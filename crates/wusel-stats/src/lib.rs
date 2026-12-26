// SPDX-License-Identifier: GPL-3.0-or-later

//! The numbers of buildings and units that people can change, as plain data.
//!
//! Every game's rules list theirs ([`Stat`]) and take a sparse list of changes
//! ([`Changes`]) when a match begins. The options page is built from the list
//! alone, so a new number needs no work there. Changes belong to a preset and
//! are shared as text, for years: see the rules at [`Stat::name`].

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a number belongs to; the interface knows its picture and its title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Subject {
    Building,
    /// Settlers, soldiers and vehicles.
    Unit,
    Good,
    /// Magic.
    Spell,
    /// Of the whole game.
    General,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// Goods, people, animals.
    Pieces,
    Milliseconds,
    Percent,
    /// Health, damage, mana: whatever the game counts.
    Points,
    /// Distance on the map.
    Fields,
    /// 0 or 1.
    Switch,
    /// The number of a balance that others made (`wusel-balance`), 0 for none: all other numbers
    /// begin with what it says.
    Balance,
}

/// One number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stat {
    /// Lower case, parts divided by dots, no game and no tribe:
    /// `woodcutter.cost.boards`. For ever: presets that people keep and share
    /// name it. If it has to change, list the old name in [`Stat::old`]; if its
    /// meaning changes, take a new name.
    pub name: String,
    /// Former names.
    pub old: &'static [&'static str],
    pub subject: Subject,
    /// The subject's name in the game's rules (`BUILDING_WOODCUTTERHUT`), for
    /// its picture and title.
    pub of: String,
    /// The last part of the name (`cost.boards`): the row's title in the options,
    /// the same for all subjects.
    pub field: String,
    /// The game's number for the tribe if the numbers differ by tribe; `None`:
    /// one for all.
    pub tribe: Option<u8>,
    pub unit: Unit,
    pub original: i32,
    pub min: i32,
    pub max: i32,
}

/// Changed numbers of one game, by name; for one tribe with its number in front:
/// `2/woodcutter.cost.boards`. A change for one tribe is stronger than one for
/// all.
///
/// Names this version does not know stay in the list: a preset passes through
/// an old version unharmed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Changes(pub BTreeMap<String, i32>);

/// What a list of changes means for this version.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Not known here.
    pub unknown: Vec<String>,
    /// Outside the limits, with the value that is taken.
    pub limited: Vec<(String, i32)>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn find(&self, stat: &Stat, tribe: Option<u8>) -> Option<i32> {
        std::iter::once(stat.name.as_str()).chain(stat.old.iter().copied()).find_map(|name| match tribe {
            Some(t) => self.0.get(&format!("{t}/{name}")),
            None => self.0.get(name),
        }.copied())
    }

    /// The number to play with.
    pub fn value(&self, stat: &Stat) -> i32 {
        let own = stat.tribe.and_then(|t| self.find(stat, Some(t)));
        own.or_else(|| self.find(stat, None)).map_or(stat.original, |v| v.clamp(stat.min, stat.max))
    }

    /// Change a number, for its tribe only if it has one. The original value
    /// takes the change away, unless one for all tribes would show through.
    pub fn set(&mut self, stat: &Stat, value: i32) {
        let key = |name: &str| stat.tribe.map_or_else(|| name.to_owned(), |t| format!("{t}/{name}"));
        for name in std::iter::once(stat.name.as_str()).chain(stat.old.iter().copied()) {
            self.0.remove(&key(name));
        }
        let value = value.clamp(stat.min, stat.max);
        if self.value(stat) != value {
            self.0.insert(key(&stat.name), value);
        }
    }

    /// What cannot be taken as it is, to tell people.
    pub fn report(&self, stats: &[Stat]) -> Report {
        let mut limits: BTreeMap<&str, (i32, i32)> = BTreeMap::new();
        for s in stats {
            for name in std::iter::once(s.name.as_str()).chain(s.old.iter().copied()) {
                // the numbers of tribes may have different limits: the widest
                let l = limits.entry(name).or_insert((s.min, s.max));
                *l = (l.0.min(s.min), l.1.max(s.max));
            }
        }
        let mut report = Report::default();
        for (key, &value) in &self.0 {
            let name = key.split_once('/').map_or(key.as_str(), |(_, name)| name);
            match limits.get(name) {
                None => report.unknown.push(key.clone()),
                Some(&(min, max)) if value.clamp(min, max) != value => report.limited.push((key.clone(), value.clamp(min, max))),
                Some(_) => {}
            }
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boards(tribe: Option<u8>, original: i32) -> Stat {
        Stat {
            name: "woodcutter.cost.boards".into(),
            old: &["lumberjack.boards"],
            subject: Subject::Building,
            of: "BUILDING_WOODCUTTERHUT".into(),
            field: "cost.boards".into(),
            tribe,
            unit: Unit::Pieces,
            original,
            min: 0,
            max: 20,
        }
    }

    #[test]
    fn a_tribe_is_stronger_than_all() {
        let (all, romans, mayans) = (boards(None, 2), boards(Some(0), 2), boards(Some(2), 3));
        let mut c = Changes::default();
        assert_eq!([&all, &romans, &mayans].map(|s| c.value(s)), [2, 2, 3]);
        c.set(&mayans, 5);
        assert_eq!([&all, &romans, &mayans].map(|s| c.value(s)), [2, 2, 5]);
        c.set(&all, 7);
        assert_eq!([&all, &romans, &mayans].map(|s| c.value(s)), [7, 7, 5]);
        c.set(&romans, 2);
        assert_eq!([&all, &romans, &mayans].map(|s| c.value(s)), [7, 2, 5], "the original value, against the one for all");
        c.set(&all, 2);
        c.set(&mayans, 3);
        c.set(&romans, 2);
        assert!(c.is_empty(), "{c:?}");
        c.set(&all, 500);
        assert_eq!(c.value(&all), 20);
    }

    #[test]
    fn old_and_foreign_names_stay() {
        let json = r#"{"2/gone.speed":3,"lumberjack.boards":9,"woodcutter.cost.boards":99}"#;
        let mut c: Changes = serde_json::from_str(json).unwrap();
        let s = boards(None, 2);
        assert_eq!(c.value(&s), 20);
        assert_eq!(c.report(&[s.clone()]), Report { unknown: vec!["2/gone.speed".into()], limited: vec![("woodcutter.cost.boards".into(), 20)] });
        c.0.remove("woodcutter.cost.boards");
        assert_eq!(c.value(&s), 9);
        c.set(&s, 4);
        assert_eq!(serde_json::to_string(&c).unwrap(), r#"{"2/gone.speed":3,"woodcutter.cost.boards":4}"#);
    }
}
