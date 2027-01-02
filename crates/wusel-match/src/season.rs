// SPDX-License-Identifier: GPL-3.0-or-later

//! The best lists of Settlers IV: alone on a map that is the same for everybody, with the same rules,
//! for the largest army. What counts is one number, the [`might`] of an army, measured twice
//! ([`List::minutes`]); the first time counts double ([`result`]).
//!
//! No rule of a match asks for any of this. The numbers come out of the chronicle
//! ([`crate::chronicle`]), which every match has, so a recording of a match says what it is worth.
//! When a season begins and ends is not known here: it has a name ([`SEASON`]), and results of
//! different names never stand in one list.

use crate::chronicle::Number;
use crate::figures::{FIGURES, Figure};
use crate::setup::{Device, MapData, RulesName, Setup, Tribe, Wish};
use crate::{GameId, Match, Order};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::path::PathBuf;
use wusel_options::{Game as Family, Preset};

/// The season that matches begun now count for. Every season has lists of its own.
pub const SEASON: &str = "preseason";

/// The preset with the rules and the balance of this season. (`ubo` is the newest version of that
/// balance. A season whose balance stays as it is has the name of one version here.)
const BALANCE: &str = "ubo";

/// The maps of this season, by their keys (`wusel-mapkeys`).
pub const MAPS: &[&str] = &["JSHKFBH0"];

/// Who can be played: Romans, Vikings, Mayans, Trojans. Each has lists of its own.
pub const TRIBES: [u8; 4] = [0, 1, 2, 4];

/// More fighting strength than that does not count.
const MOST_STRENGTH: u32 = 150;

/// What an army is worth: soldiers of level 1, 2 and 3 count 1, 2 and 8, squad leaders like those of
/// level 3, times the fighting strength in percent. To that comes the mana collected since the start,
/// at most a quarter as much. Always rounded down.
pub fn might(levels: [u32; 4], strength: u32, mana: u32) -> u32 {
    let [one, two, three, leaders] = levels.map(u64::from);
    let army = (8 * (three + leaders) + 2 * two + one) * u64::from(strength.min(MOST_STRENGTH)) / 100;
    (army + u64::from(mana).min(army / 4)).min(u32::MAX.into()) as u32
}

/// What a match is worth: the first measurement counts double.
pub fn result(first: u32, second: u32) -> u32 {
    first.saturating_mul(2).saturating_add(second)
}

/// How much there is at the start, and when the army is measured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum List {
    /// Many resources, many goods.
    #[default]
    Hghg,
    /// Many resources, few goods.
    Hglg,
}

impl List {
    pub const ALL: [List; 2] = [List::Hghg, List::Hglg];

    /// As players call it, and in lower case its name in files and for a platform.
    pub fn name(self) -> &'static str {
        match self {
            List::Hghg => "HGHG",
            List::Hglg => "HGLG",
        }
    }

    /// The army is measured when so many minutes are over. With the second time the match is done.
    pub fn minutes(self) -> [u32; 2] {
        match self {
            List::Hghg => [60, 70],
            List::Hglg => [90, 100],
        }
    }

    /// As in [`Setup::goods`].
    fn goods(self) -> u8 {
        match self {
            List::Hghg => 3,
            List::Hglg => 1,
        }
    }
}

/// An army when it was measured. Squad leaders are among those of level 3.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Army {
    /// By level.
    pub soldiers: [u32; 3],
    /// In percent, as the statistics have it.
    pub strength: u32,
    /// Collected since the start.
    pub mana: u32,
    pub might: u32,
}

/// That a match is one for the lists. It goes along with savegames and recordings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Contest {
    pub season: String,
    pub list: List,
    /// The key of the map.
    pub map: String,
    pub tribe: u8,
    /// This match's own number, to know it again. Nothing in the match comes from it: chance is the same
    /// for everybody.
    pub number: u64,
    /// It has been played to the end; what comes after that does not count.
    pub done: bool,
}

impl Contest {
    pub fn new(list: List, map: &str, tribe: u8, number: u64) -> Contest {
        Contest { season: SEASON.into(), list, map: map.into(), tribe, number, done: false }
    }

    /// The match, the same for everybody: the left place for `name`, all others closed, and no wish
    /// but the tribe. `None`: this map, this tribe or this season cannot be played with this version.
    //
    // "Stay in your own quarter" is to be switched on here as soon as there is a rule for it, beside
    // `peace_axis`: alone in a match nobody else is there whose half that rule could keep.
    pub fn setup(&self, map: &MapData, name: &str) -> Option<Setup> {
        if self.season != SEASON || !MAPS.contains(&self.map.as_str()) || !TRIBES.contains(&self.tribe) {
            return None;
        }
        let preset = Preset::by_id(BALANCE)?;
        // (scripts can ask for the name, so it is part of the match: not one that is another in every language)
        let mut s = Setup::for_map(map, &self.map, "", vec![GameId::S4]).ok()?;
        let place = left(map)?;
        let mut options = preset.rules(&[Family::S4]);
        for (key, value) in [("peaceful", 1), ("peace_axis", 1), ("peace_time", 0), ("cheats", 0), ("repeat_map", 0)] {
            options.retain(|o| o.0 != key);
            options.push((key.into(), value));
        }
        s.set_options(options);
        s.starts_as_optioned();
        s.set_changes(GameId::S4, preset.numbers(Family::S4).clone());
        s.called = RulesName { id: BALANCE.into(), ..RulesName::default() };
        s.goods = self.list.goods();
        for (n, p) in (1..).zip(&mut s.places) {
            (p.computer, p.closed) = (None, n != place);
        }
        // (the only place that is left)
        s.apply(0, Wish::Join { local: 0, name: name.into(), device: Device::Mouse });
        s.apply(0, Wish::Tribe { local: 0, tribe: Some(Tribe { game: GameId::S4, number: self.tribe }) });
        (s.players_of(0) == [place]).then_some(s)
    }

    /// Both measurements, once the match has come so far.
    pub fn score(&self, m: &Match, player: u8) -> Option<[Army; 2]> {
        let [first, second] = self.list.minutes();
        // (most of the time it is not so late yet)
        let second = m.army_at(player, second)?;
        Some([m.army_at(player, first)?, second])
    }

    /// The file the map would be called after ([`MapData::open`] needs no file for it). It is fixed here, as one
    /// key makes different land with and without rivers that reach the sea.
    pub fn file(&self) -> PathBuf {
        file_of(&self.map)
    }
}

/// [`Contest::file`] of a map of a season.
pub fn file_of(map: &str) -> PathBuf {
    format!("RD_{map}-sea.s4world").into()
}

/// An order that there cannot be in such a match of `player`: only that one plays, without cheats and without
/// a computer player in the own place.
pub fn forbids(player: u8, issuer: u8, order: &Order) -> bool {
    issuer != player || matches!(order, Order::Cheat(_) | Order::Computer { .. })
}

/// The place that is furthest to the left on the screen, where the land is a slanted rectangle.
fn left(map: &MapData) -> Option<u8> {
    let MapData::S4(map) = map else { return None };
    let players = map.players().ok()?;
    let (n, _) = (1..).zip(&players).min_by_key(|(_, p)| 2 * i64::from(p.start.0) - i64::from(p.start.1))?;
    Some(n)
}

impl Match {
    /// What the chronicle says of somebody's army when so many minutes were over. `None`: it is not
    /// so late yet, or the match is from a version that did not write all of it down.
    pub fn army_at(&self, player: u8, minute: u32) -> Option<Army> {
        let c = self.chronicle();
        if c.until()? < minute {
            return None;
        }
        let of = |f: &Figure| {
            let all = c.changes(player, f);
            all.iter().rev().find(|(m, _)| *m <= minute).map(|(_, v)| *v)
        };
        let called = |key: &str| FIGURES.iter().find(|f| f.key == key).and_then(of);
        Some(Army {
            soldiers: [called("level-1")?, called("level-2")?, called("level-3")? + called("leaders")?],
            strength: of(Number::Strength.figure())?,
            mana: called("mana")?,
            might: called("might")?,
        })
    }
}

/// One line of a best list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub name: String,
    pub tribe: u8,
    /// [`result`]. What else is known of it may be missing in lists that come from elsewhere.
    pub result: u32,
    pub armies: Option<[Army; 2]>,
    /// When it was played, in seconds since 1970.
    pub at: i64,
    /// Others have played the recording again, and it came to the same.
    pub checked: bool,
    /// Whoever sits here.
    pub own: bool,
    /// What the recording is called where the list comes from; empty: there is none.
    pub recording: String,
}

/// The best first, and with the same result whoever was earlier.
pub fn order(a: &Entry, b: &Entry) -> Ordering {
    b.result.cmp(&a.result).then(a.at.cmp(&b.at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_army_is_worth() {
        assert_eq!(might([36, 20, 262, 0], 118, 310), 2872);
        assert_eq!(might([600, 40, 0, 0], 112, 120), 881);
        assert_eq!(might([40, 20, 60, 0], 105, 900), 735, "mana is at most a quarter of the army");
        assert_eq!(might([40, 20, 50, 10], 105, 900), 735, "a squad leader counts like a soldier of level 3");
        assert_eq!(might([100, 0, 0, 0], 300, 0), 150, "no more than 150 %");
        assert_eq!(might([0; 4], 150, 5000), 0, "no army, no mana");
        assert_eq!(might([1, 0, 0, 0], 99, 0), 0);
        assert_eq!(might([u32::MAX; 4], 150, u32::MAX), u32::MAX);
        assert_eq!(result(2872, 3814), 9558);
    }

    #[test]
    fn the_best_is_first_and_then_the_earlier_one() {
        let e = |result, at| Entry { result, at, ..Entry::default() };
        let mut all = [e(5, 1), e(9, 30), e(9, 20), e(7, 0)];
        all.sort_by(order);
        assert_eq!(all.map(|e| (e.result, e.at)), [(9, 20), (9, 30), (7, 0), (5, 1)]);
    }

    /// What files and platforms call it stays as it is.
    #[test]
    fn the_names_in_files() {
        let c = Contest::new(List::Hglg, MAPS[0], 4, u64::MAX);
        let text = serde_json::to_string(&c).unwrap();
        assert_eq!(text, r#"{"season":"preseason","list":"hglg","map":"JSHKFBH0","tribe":4,"number":18446744073709551615,"done":false}"#);
        assert_eq!(serde_json::from_str::<Contest>(&text).unwrap(), c);
        assert_eq!(serde_json::from_str::<Contest>("{}").unwrap(), Contest::default());
        for l in List::ALL {
            assert_eq!(serde_json::to_string(&l).unwrap(), format!("\"{}\"", l.name().to_lowercase()));
        }
    }
}
