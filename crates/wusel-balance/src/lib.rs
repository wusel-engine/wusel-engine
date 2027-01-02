// SPDX-License-Identifier: GPL-3.0-or-later

//! Balances: numbers of a game that a community agreed on and that people know by a name and a
//! version. Here are the differences to the game's own numbers, nothing else, in the words of this
//! engine (see `wusel-stats`).
//!
//! A match says which one it is played with in a single number, [`KEY`] among its changed numbers.
//! So the lobby, a savegame and a replay carry it like any other changed number, a player's own
//! changes lie on top of it, and a match goes on with the version it began with, whatever is new.
//! For that reason a file in `data` never changes once it was in a release: what is new gets a
//! file and a number of its own (a test knows the checksums).

mod files;

use std::{collections::BTreeMap, sync::LazyLock};
use wusel_stats::Changes;

/// The changed number that names a balance; 0: none.
pub const KEY: &str = "balance";

/// The balances of one kind, version after version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Family {
    /// The Ultimate Balance Option of Settlers United.
    Ubo,
    /// What was to become the next one, for those who tried it. Its makers call it UBO-Test. Nobody is offered it any more;
    /// matches, savegames, recordings and presets with it go on.
    UboTest,
    /// The community patch, which nobody goes on with.
    Community,
}

impl Family {
    pub const ALL: [Family; 3] = [Family::Ubo, Family::UboTest, Family::Community];

    /// Those that are played: their newest versions are presets that everybody sees, in this order.
    pub const PLAYED: [Family; 1] = [Family::Ubo];

    /// Those whose tag alone is the name of a preset, that of their newest version: the same, and what was played before,
    /// because settings and matches may still call it so.
    pub const FOLLOWED: [Family; 2] = [Family::Ubo, Family::UboTest];

    /// In the names of presets. For ever.
    pub fn tag(self) -> &'static str {
        match self {
            Family::Ubo => "ubo",
            Family::UboTest => "ubo-test",
            Family::Community => "community",
        }
    }

    pub fn by_tag(tag: &str) -> Option<Family> {
        Family::ALL.into_iter().find(|f| f.tag() == tag)
    }

    /// People who play with it know that it is not settled yet.
    pub fn preview(self) -> bool {
        self == Family::UboTest
    }
}

/// Which cells on the ground: under the building, levelled for it, …
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    Building,
    Dig,
    Block,
    Free,
    Water,
    WaterBlock,
    WaterFree,
}

const PARTS: [(&str, Part); 7] = [
    ("building", Part::Building),
    ("dig", Part::Dig),
    ("block", Part::Block),
    ("free", Part::Free),
    ("water", Part::Water),
    ("waterblock", Part::WaterBlock),
    ("waterfree", Part::WaterFree),
];

/// What is different about the ground plan of a building. Places count from the building's own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ground {
    /// Cells that a part has and the game's own does not, or the other way round.
    pub cells: BTreeMap<Part, Vec<(i32, i32)>>,
    pub door: Option<(i32, i32)>,
    pub flag: Option<(i32, i32)>,
    /// Where builders stand, and which way they look.
    pub builders: Option<Vec<(i32, i32, i32)>>,
}

impl Ground {
    fn is_empty(&self) -> bool {
        *self == Ground::default()
    }
}

/// One version.
#[derive(Debug, Clone)]
pub struct Balance {
    /// What matches call it. For ever.
    pub number: i32,
    pub family: Family,
    /// As its makers call it; empty if they only have dates.
    pub version: String,
    /// 2026-09-30.
    pub date: String,
    /// Everything that is different from the game's own numbers, not only what came with this
    /// version.
    pub changes: Changes,
    /// By tribe and by the building's name in the game's files.
    pub grounds: BTreeMap<(u8, String), Ground>,
}

impl Balance {
    /// `ubo-4-0-6-2026-09-30`: the name of the preset that stays with this version.
    pub fn id(&self) -> String {
        [self.family.tag(), &self.version, &self.date].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-").replace('.', "-")
    }
}

/// All balances of a game (`s4`), the oldest of a family first.
pub fn all(game: &str) -> &'static [Balance] {
    static S4: LazyLock<Vec<Balance>> = LazyLock::new(|| read(files::S4));
    if game == "s4" { &S4 } else { &[] }
}

pub fn find(game: &str, number: i32) -> Option<&'static Balance> {
    all(game).iter().find(|b| b.number == number)
}

pub fn newest(game: &str, family: Family) -> Option<&'static Balance> {
    all(game).iter().rfind(|b| b.family == family)
}

/// The number of the balance these changes ask for, known or not.
pub fn number(changes: &Changes) -> Option<i32> {
    changes.0.get(KEY).copied().filter(|n| *n > 0)
}

/// The balance these changes begin with.
pub fn chosen(game: &str, changes: &Changes) -> Option<&'static Balance> {
    find(game, number(changes)?)
}

/// These changes ask for a balance that came after this version of the engine.
pub fn unknown(game: &str, changes: &Changes) -> Option<i32> {
    number(changes).filter(|n| find(game, *n).is_none())
}

fn read(files: &[(i32, &str)]) -> Vec<Balance> {
    let mut all: Vec<Balance> = Vec::new();
    for &(number, text) in files {
        // (what is in the repository is right: the tests read all of it)
        match one(number, text, &all) {
            Ok(b) => all.push(b),
            Err(line) => debug_assert!(false, "balance {number}: {line}"),
        }
    }
    all
}

/// A line is a word and what it says: `family ubo`, `2/woodcutter.cost.boards 3`,
/// `ground 1 BUILDING_CASTLE door 0,3`; `-` takes back what the version before had.
fn one(number: i32, text: &str, before: &[Balance]) -> Result<Balance, String> {
    let mut b = Balance {
        number,
        family: Family::Ubo,
        version: String::new(),
        date: String::new(),
        changes: Changes::default(),
        grounds: BTreeMap::new(),
    };
    // (whose ground plans this file has already begun to say anew)
    let mut told: Vec<(u8, String)> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let wrong = || line.to_owned();
        match word {
            "family" => b.family = Family::by_tag(rest).ok_or_else(wrong)?,
            "version" => b.version = rest.into(),
            "date" => b.date = rest.into(),
            "after" => {
                let last = rest.parse().ok().and_then(|n: i32| before.iter().find(|x| x.number == n)).ok_or_else(wrong)?;
                (b.changes, b.grounds) = (last.changes.clone(), last.grounds.clone());
            }
            "ground" => {
                let mut words = rest.splitn(4, ' ');
                let tribe = words.next().and_then(|t| t.parse().ok()).ok_or_else(wrong)?;
                let whose = (tribe, words.next().ok_or_else(wrong)?.to_owned());
                let (part, places) = (words.next().ok_or_else(wrong)?, words.next().unwrap_or(""));
                if !told.contains(&whose) {
                    b.grounds.remove(&whose);
                    told.push(whose.clone());
                }
                if part == "-" {
                    continue;
                }
                let places = places.split_whitespace().map(numbers).collect::<Option<Vec<_>>>().ok_or_else(wrong)?;
                let pairs = || places.iter().map(|p| <[i32; 2]>::try_from(&p[..]).ok().map(|[x, y]| (x, y))).collect::<Option<Vec<_>>>();
                let g = b.grounds.entry(whose).or_default();
                match part {
                    "door" => g.door = Some(pairs().and_then(|p| p.first().copied()).ok_or_else(wrong)?),
                    "flag" => g.flag = Some(pairs().and_then(|p| p.first().copied()).ok_or_else(wrong)?),
                    "builders" => {
                        let all = places.iter().map(|p| <[i32; 3]>::try_from(&p[..]).ok().map(|[x, y, d]| (x, y, d)));
                        g.builders = Some(all.collect::<Option<_>>().ok_or_else(wrong)?);
                    }
                    _ => {
                        let part = PARTS.iter().find(|p| p.0 == part).ok_or_else(wrong)?.1;
                        g.cells.insert(part, pairs().ok_or_else(wrong)?);
                    }
                }
            }
            name => {
                if rest == "-" {
                    b.changes.0.remove(name);
                } else {
                    b.changes.0.insert(name.into(), rest.parse().map_err(|_| wrong())?);
                }
            }
        }
    }
    b.grounds.retain(|_, g| !g.is_empty());
    if b.date.is_empty() { Err("no date".into()) } else { Ok(b) }
}

/// `3,-4`
fn numbers(place: &str) -> Option<Vec<i32>> {
    place.split(',').map(|n| n.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_what_differs_from_the_one_before() {
        let first = "family ubo\nversion 1.0\ndate 2021-11-04\na.b 1\n2/a.c 5\nground 1 HUT door 1,2\nground 1 HUT block 3,4 -5,6\nground 2 HUT builders 1,2,5";
        let second = "# more\nfamily ubo\nversion 1.1\ndate 2021-12-04\nafter 101\na.b 2\n2/a.c -\nground 1 HUT flag 7,8\nground 2 HUT -";
        let all = read(&[(101, first), (102, second)]);
        assert_eq!(all[0].id(), "ubo-1-0-2021-11-04");
        assert_eq!(all[1].changes.0, BTreeMap::from([("a.b".into(), 2)]));
        let hut = (1, "HUT".to_owned());
        assert_eq!(all[0].grounds[&hut].cells[&Part::Block], [(3, 4), (-5, 6)]);
        assert_eq!(all[1].grounds.len(), 1);
        assert_eq!(all[1].grounds[&hut], Ground { flag: Some((7, 8)), ..Ground::default() }, "a plan is said as a whole");
        assert!(one(103, "family moon\ndate 1", &all).is_err());
        assert!(one(103, "date 1\nafter 99", &all).is_err());
        assert!(one(103, "date 1\na.b x", &all).is_err());
    }

    #[test]
    fn all_files_can_be_read() {
        let mut ids = std::collections::BTreeSet::new();
        for &(number, text) in files::S4 {
            let b = find("s4", number).unwrap_or_else(|| panic!("{number} cannot be read"));
            assert!(ids.insert(b.id()), "{} is there twice", b.id());
            assert!(!b.changes.is_empty() && !b.changes.0.contains_key(KEY), "{number}");
            assert!(b.date.len() == 10 && b.id().chars().all(|c| c.is_ascii_alphanumeric() || c == '-'), "{}", b.id());
            assert!(text.starts_with("# Copyright (c) 2021 Settlers United\n# MIT\n"), "{number}");
        }
        for f in Family::ALL {
            let dates: Vec<_> = all("s4").iter().filter(|b| b.family == f).map(|b| (b.number, &b.date)).collect();
            assert!(!dates.is_empty() && dates.is_sorted(), "{f:?}: {dates:?}");
            assert_eq!(newest("s4", f).map(|b| b.number), dates.last().map(|d| d.0));
        }
    }

    /// Matches, savegames and replays name them by their number: what was in a release stays as it is.
    /// A new version gets a new file and a line here.
    #[test]
    fn released_files_never_change() {
        let sum = |text: &str| text.bytes().filter(|b| *b != b'\r').fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        let now: String = files::S4.iter().map(|(n, text)| format!("s4 {n} {:016x}\n", sum(text))).collect();
        let known = include_str!("../data/released.txt").replace('\r', "");
        for line in known.lines() {
            assert!(now.lines().any(|l| l == line), "changed since its release: {line}");
        }
        assert_eq!(now, known, "data/released.txt does not have all of them");
    }
}
