// SPDX-License-Identifier: GPL-3.0-or-later

//! Which releases can play together.
//!
//! Not the release decides, but
//!
//! - the **rules**: one number per game that changes when a match could go another way
//!   (`wusel_rules`). Only those of the games in the match count;
//! - the **messages** ([`crate::msg`]): every release says which protocol it speaks and which is the
//!   oldest it still understands.
//!
//! Releases before protocol 19 know neither. They play only with exactly the same release, as they
//! always did.

use crate::msg::{OLDEST, PROTOCOL};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wusel_match::GameId;
use wusel_match::setup::is_mix;

/// The numbers of the rules by the name of their part (`s4`, see `wusel_rules::NUMBERS`). Empty:
/// not known, the release is older than they are.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Rules(pub BTreeMap<String, u64>);

impl Rules {
    pub fn own() -> Rules {
        Rules(wusel_rules::NUMBERS.iter().map(|(part, n)| (part.to_string(), *n)).collect())
    }

    pub fn is_known(&self) -> bool {
        !self.0.is_empty()
    }

    /// What a match of these games is played by. `scripted`: its map or a mode has a script
    /// ([`wusel_match::script`]).
    fn parts(games: &[GameId], scripted: bool) -> Vec<&'static str> {
        let part = |g: &GameId| match g {
            GameId::S1 | GameId::S2 => "s2",
            GameId::S3 => "s3",
            GameId::S4 => "s4",
            GameId::Wl => "wl",
        };
        let mut all: Vec<&str> = games.iter().map(part).collect();
        if is_mix(games) {
            // (such a match is always played on the ground of Settlers IV)
            all.extend(["s4", "mixed"]);
        }
        if scripted {
            all.push("script");
        }
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Whether a match of these games goes the same way with both.
    pub fn same(&self, other: &Rules, games: &[GameId], scripted: bool) -> bool {
        Rules::parts(games, scripted).into_iter().all(|p| self.0.get(p).is_some_and(|n| other.0.get(p) == Some(n)))
    }

    /// Whether what holds several games in one match together is the same.
    pub fn same_mix(&self, other: &Rules) -> bool {
        self.0.get("mixed") == other.0.get("mixed")
    }

    /// The same for scripts of maps and modes.
    pub fn same_scripts(&self, other: &Rules) -> bool {
        self.0.get("script") == other.0.get("script")
    }

    /// Those that matter for these games: what a room keeps.
    pub fn of(&self, games: &[GameId]) -> Rules {
        let parts = Rules::parts(games, false);
        Rules(self.0.iter().filter(|(p, _)| parts.contains(&p.as_str())).map(|(p, n)| (p.clone(), *n)).collect())
    }

    /// One word for the rules of a match of these games, to compare as it is: `s4-0123456789abcdef`,
    /// `mixed.s2.s4-…`. At most 40 letters, digits, dots and dashes; `None` if one is not known.
    pub fn word(&self, games: &[GameId]) -> Option<String> {
        self.word_of(&Rules::parts(games, false))
    }

    /// The same for a match as it is, with its scripts: what a replay keeps.
    pub fn word_for(&self, m: &wusel_match::Match) -> Option<String> {
        self.word_of(&Rules::parts(&m.games(), m.scripts().is_some()))
    }

    /// Whether such a word of another release is ours, too.
    pub fn has(&self, word: &str) -> bool {
        let Some((parts, _)) = word.rsplit_once('-') else { return false };
        self.word_of(&parts.split('.').collect::<Vec<_>>()).as_deref() == Some(word)
    }

    fn word_of(&self, parts: &[&str]) -> Option<String> {
        wusel_rules::word(parts, |p| self.0.get(p).copied())
    }
}

/// A [`Rules::word`] together with the messages this release understands: what a service compares
/// that brings people together (`wusel_rules::stamp`).
pub fn stamp(word: &str) -> String {
    wusel_rules::stamp(word, OLDEST)
}

/// All stamps of this release: one for every game and for every mix of games.
pub fn stamps() -> Vec<String> {
    wusel_rules::stamps(OLDEST)
}

/// The games a word or a stamp is about (Settlers I has the rules of II and counts as it).
pub fn games_of(stamp: &str) -> Vec<GameId> {
    let game = |p: &str| match p {
        "s2" => Some(GameId::S2),
        "s3" => Some(GameId::S3),
        "s4" => Some(GameId::S4),
        "wl" => Some(GameId::Wl),
        _ => None,
    };
    stamp.split_once('-').map_or(Vec::new(), |(parts, _)| parts.split('.').filter_map(game).collect())
}

/// `s2=0123456789abcdef,s4=…`: for services that carry short texts.
impl std::fmt::Display for Rules {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (n, (part, number)) in self.0.iter().enumerate() {
            write!(f, "{}{part}={number:016x}", if n > 0 { "," } else { "" })?;
        }
        Ok(())
    }
}

/// What cannot be read is not there.
impl From<&str> for Rules {
    fn from(text: &str) -> Rules {
        let one = |t: &str| t.split_once('=').and_then(|(p, n)| Some((p.trim().to_string(), u64::from_str_radix(n.trim(), 16).ok()?)));
        Rules(text.split(',').filter_map(one).collect())
    }
}

/// What others have to know about a program to play with it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    /// The [`PROTOCOL`] it speaks; 0: not known.
    pub protocol: u32,
    /// The oldest one it understands; 0: only its own.
    pub oldest: u32,
    pub rules: Rules,
}

/// Why two releases cannot play together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    /// The match would go another way on each machine.
    Rules,
    /// They do not understand each other's messages.
    Messages,
}

impl Release {
    /// This program.
    pub fn own() -> Release {
        Release { version: crate::udp::VERSION.into(), protocol: PROTOCOL, oldest: OLDEST, rules: Rules::own() }
    }

    /// One of which only the version is known.
    pub fn named(version: &str) -> Release {
        Release { version: version.into(), ..Release::default() }
    }

    /// Whether each can read what the other one sends.
    pub fn speaks_with(&self, other: &Release) -> bool {
        let oldest = |r: &Release| if r.oldest == 0 { r.protocol } else { r.oldest };
        match (self.protocol, other.protocol) {
            (0, _) | (_, 0) => self.version == other.version,
            (a, b) => a >= oldest(other) && b >= oldest(self),
        }
    }

    /// What keeps the two from a match of these games together.
    pub fn apart(&self, other: &Release, games: &[GameId], scripted: bool) -> Option<Why> {
        if !self.speaks_with(other) {
            return Some(Why::Messages);
        }
        let same = match self.rules.is_known() && other.rules.is_known() {
            true => self.rules.same(&other.rules, games, scripted),
            false => self.version == other.version,
        };
        (!same).then_some(Why::Rules)
    }
}

/// A match that this release cannot take part in. The client shows a way out; everybody else its
/// text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Other {
    /// What the match is played with.
    pub release: Release,
    pub why: Why,
    pub games: Vec<GameId>,
}

impl std::fmt::Display for Other {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let games: Vec<&str> = self.games.iter().map(|g| g.title()).collect();
        let v = &self.release.version;
        match self.why {
            Why::Rules if !games.is_empty() => write!(f, "this match needs release {v}: its rules of {} are not those of yours", games.join(", ")),
            _ => write!(f, "this match needs release {v}: it and yours do not understand each other"),
        }
    }
}

impl std::error::Error for Other {}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(version: &str, protocol: u32, oldest: u32, rules: &str) -> Release {
        Release { version: version.into(), protocol, oldest, rules: rules.into() }
    }

    #[test]
    fn the_rules_decide_and_not_the_release() {
        let a = release("0.5.2000", 19, 19, "s2=1,s3=2,s4=3,wl=4,mixed=5");
        let b = release("0.5.2100", 20, 19, "s2=1,s3=9,s4=3,wl=4,mixed=5");
        assert_eq!(a.apart(&b, &[GameId::S4], false), None);
        assert_eq!(a.apart(&b, &[GameId::S1], false), None);
        assert_eq!(a.apart(&b, &[GameId::S2, GameId::S4], false), None);
        assert_eq!(a.apart(&b, &[GameId::S3], false), Some(Why::Rules));
        assert_eq!(b.apart(&a, &[GameId::S3, GameId::S4], false), Some(Why::Rules));
        // the same release with other rules (somebody builds their own)
        assert_eq!(a.apart(&Release { version: a.version.clone(), ..b.clone() }, &[GameId::S3], false), Some(Why::Rules));
        // what holds two games together matters only when there are two
        let c = release("0.5.2200", 20, 19, "s2=1,s3=2,s4=3,wl=4,mixed=6");
        assert_eq!((a.apart(&c, &[GameId::S4], false), a.apart(&c, &[GameId::S1, GameId::S2], false)), (None, None));
        assert_eq!(a.apart(&c, &[GameId::S2, GameId::S4], false), Some(Why::Rules));
        // and the scripts only when there are some
        let (d, e) = (release("0.6.0", 20, 19, "s4=3,script=1"), release("0.6.1", 20, 19, "s4=3,script=2"));
        assert_eq!((d.apart(&e, &[GameId::S4], false), d.apart(&e, &[GameId::S4], true)), (None, Some(Why::Rules)));
        assert_eq!(a.apart(&d, &[GameId::S4], true), Some(Why::Rules));
        // a part that one of them does not know is not the same
        assert_eq!(a.apart(&release("0.6.0", 19, 19, "s3=2"), &[GameId::S4], false), Some(Why::Rules));
    }

    #[test]
    fn who_understands_whom() {
        let speaks = |a: (u32, u32), b: (u32, u32)| {
            let (a, b) = (release("1", a.0, a.1, ""), release("2", b.0, b.1, ""));
            assert_eq!(a.speaks_with(&b), b.speaks_with(&a));
            a.speaks_with(&b)
        };
        assert!(speaks((19, 19), (21, 19)));
        assert!(!speaks((19, 19), (21, 20)));
        // those before 19 only speak with their own
        assert!(!speaks((18, 0), (19, 19)) && speaks((18, 0), (18, 0)));
        // of a room we may know no more than the version
        assert!(Release::named("0.5.1083").speaks_with(&Release::named("0.5.1083")));
        assert_eq!(Release::own().apart(&Release::named("0.5.1083"), &[GameId::S4], false), Some(Why::Messages));
        assert_eq!(Release::own().apart(&Release::named(crate::udp::VERSION), &[GameId::S4], false), None);
        assert_eq!(Release::own().apart(&Release::own(), &GameId::ALL, false), None);
    }

    #[test]
    fn as_texts() {
        let own = Rules::own();
        assert_eq!(own.0.len(), 6);
        assert_eq!(Rules::from(own.to_string().as_str()), own);
        assert_eq!(Rules::from("s4=2a,nonsense,x=zz"), Rules([("s4".to_string(), 42)].into()));
        assert!(!Rules::from("").is_known());
        let r = Rules::from("s2=1,s3=2,s4=3,wl=4,mixed=5");
        assert_eq!(r.word(&[GameId::S4]).as_deref(), Some("s4-0000000000000003"));
        assert_eq!(r.word(&[GameId::S1]), r.word(&[GameId::S2]));
        let all = r.word(&[GameId::S2, GameId::S3, GameId::S4]).unwrap();
        assert!(all.starts_with("mixed.s2.s3.s4-") && all.len() <= 40, "{all}");
        assert_ne!(Some(all), Rules::from("s2=1,s3=2,s4=3,wl=4,mixed=6").word(&[GameId::S2, GameId::S3, GameId::S4]));
        assert_eq!((r.word(&[]), Rules::default().word(&[GameId::S4])), (None, None));
        for games in [&[GameId::S4][..], &[GameId::S1], &[GameId::S3, GameId::S2]] {
            let word = r.word(games).unwrap();
            assert!(r.has(&word) && !own.has(&word), "{word}");
        }
        assert!(!r.has("") && !r.has("s4") && !r.has("x-1") && !r.has("s4-3") && !r.has("-"));
        assert_eq!(r.of(&[GameId::S4]).to_string(), "s4=0000000000000003");
    }

    #[test]
    fn a_service_is_told_everything_that_can_be_played() {
        let (own, all) = (Rules::own(), stamps());
        let mut seen = std::collections::BTreeSet::new();
        for set in 1..1usize << GameId::ALL.len() {
            let games: Vec<GameId> = GameId::ALL.into_iter().enumerate().filter(|(n, _)| set >> n & 1 == 1).map(|(_, g)| g).collect();
            let word = own.word(&games).unwrap();
            assert!(all.contains(&stamp(&word)), "{games:?}");
            // (a mix is played on the ground of Settlers IV, so it names that as well)
            let named = games_of(&stamp(&word));
            assert!(games.iter().all(|g| named.contains(if *g == GameId::S1 { &GameId::S2 } else { g })), "{games:?} {named:?}");
            seen.insert(stamp(&word));
        }
        assert_eq!(seen, all.into_iter().collect());
        assert!(games_of("").is_empty() && games_of("4").is_empty() && games_of("x.y-1.2").is_empty());
    }
}
