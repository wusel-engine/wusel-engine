// SPDX-License-Identifier: GPL-3.0-or-later

//! Who leaves a match in a network, and who comes back: the computer plays for them meanwhile, and
//! everybody else is told. In a secret match also what its people agree on ([`crate::secrecy`]).

use crate::session::Session;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Whoever is back before that was not away: a slow machine that opens the match does not answer, and
/// comes back by itself.
const PATIENCE: Duration = Duration::from_secs(5);

/// The people of a match who play somewhere else, by their player number.
#[derive(Default)]
pub(crate) struct Absent {
    people: BTreeMap<u8, Person>,
    told: crate::secrecy::Told,
}

struct Person {
    name: String,
    /// Since when the computer plays for them.
    since: Option<Instant>,
    /// The others were told so.
    told: bool,
}

impl Absent {
    /// What there is to say since the last time.
    pub fn news(&mut self, session: &Session) -> Vec<String> {
        if !session.is_multiplayer() {
            return Vec::new();
        }
        let (m, here) = (session.running(), session.players_here());
        let mut names = session.player_names();
        let others = (1..=m.players()).filter(|p| !here.contains(p));
        let mut news = self.look(others.map(|p| (p, names.remove(&p), m.computer(p).is_some())), Instant::now());
        news.append(&mut self.told.news(session));
        news
    }

    /// `all`: every player of others, the name if somebody is there, and whether a computer plays.
    fn look(&mut self, all: impl Iterator<Item = (u8, Option<String>, bool)>, now: Instant) -> Vec<String> {
        let mut said = Vec::new();
        for (p, name, computer) in all {
            let name = name.filter(|n| !n.trim().is_empty());
            let Some(who) = self.people.get_mut(&p) else {
                // (a computer that was one from the beginning is nobody who left)
                if let Some(name) = name.filter(|_| !computer) {
                    self.people.insert(p, Person { name, since: None, told: false });
                }
                continue;
            };
            if let Some(name) = name {
                who.name = name;
            }
            let name = who.name.as_str();
            if !computer {
                who.since = None;
                if std::mem::take(&mut who.told) {
                    said.push(tr!("net-back", name = name));
                }
            } else if now.saturating_duration_since(*who.since.get_or_insert(now)) >= PATIENCE && !who.told {
                who.told = true;
                said.push(tr!("net-left", name = name));
            }
        }
        said
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_hears_who_leaves_and_comes_back() {
        let (mut a, start) = (Absent::default(), Instant::now());
        let mut look = |all: Vec<(u8, Option<&str>, bool)>, at: u64| {
            a.look(all.into_iter().map(|(p, n, c)| (p, n.map(str::to_owned), c)), start + Duration::from_secs(at))
        };
        let none: [String; 0] = [];
        assert_eq!(look(vec![(2, Some("Bernd"), false), (3, None, true)], 0), none);
        // away for a moment, as while a slow machine opens the match
        assert_eq!(look(vec![(2, None, true), (3, None, true)], 1), none);
        assert_eq!(look(vec![(2, None, true)], 5), none);
        assert_eq!(look(vec![(2, Some("Bernd"), false)], 7), none);
        // (the name is gone with the connection)
        assert_eq!(look(vec![(2, None, true), (3, None, true)], 10), none);
        assert_eq!(look(vec![(2, None, true), (3, None, true)], 15), [tr!("net-left", name = "Bernd")]);
        assert_eq!(look(vec![(2, None, true), (3, None, true)], 30), none);
        assert_eq!(look(vec![(2, Some("Bernd"), false)], 31), [tr!("net-back", name = "Bernd")]);
        assert_eq!(look(vec![(2, Some("Bernd"), false)], 40), none);
        // somebody takes a place that the computer had from the beginning: nobody was away
        assert_eq!(look(vec![(3, Some("Cora"), false)], 41), none);
        assert_eq!(look(vec![(3, None, true)], 42), none);
        assert_eq!(look(vec![(3, None, true)], 47), [tr!("net-left", name = "Cora")]);
    }
}
