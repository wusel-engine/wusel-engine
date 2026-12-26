// SPDX-License-Identifier: GPL-3.0-or-later

//! Who leaves a match in a network, and who comes back: the computer plays for them meanwhile, and
//! everybody else is told.

use crate::session::Session;
use std::collections::BTreeMap;

/// The people of a match who play somewhere else, by their player number.
#[derive(Default)]
pub(crate) struct Absent {
    people: BTreeMap<u8, Person>,
}

struct Person {
    name: String,
    away: bool,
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
        self.look(others.map(|p| (p, names.remove(&p), m.computer(p).is_some())))
    }

    /// `all`: every player of others, the name if somebody is there, and whether a computer plays.
    fn look(&mut self, all: impl Iterator<Item = (u8, Option<String>, bool)>) -> Vec<String> {
        let mut said = Vec::new();
        for (p, name, computer) in all {
            let name = name.filter(|n| !n.trim().is_empty());
            let Some(who) = self.people.get_mut(&p) else {
                // (a computer that was one from the beginning is nobody who left)
                if let Some(name) = name.filter(|_| !computer) {
                    self.people.insert(p, Person { name, away: false });
                }
                continue;
            };
            if let Some(name) = name {
                who.name = name;
            }
            if who.away != computer {
                who.away = computer;
                let name = who.name.as_str();
                said.push(if computer { tr!("net-left", name = name) } else { tr!("net-back", name = name) });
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
        let mut a = Absent::default();
        let bernd = || Some("Bernd".to_string());
        assert!(a.look([(2, bernd(), false), (3, None, true)].into_iter()).is_empty());
        // (the name is gone with the connection)
        assert_eq!(a.look([(2, None, true), (3, None, true)].into_iter()), [tr!("net-left", name = "Bernd")]);
        assert!(a.look([(2, None, true), (3, None, true)].into_iter()).is_empty());
        assert_eq!(a.look([(2, bernd(), false)].into_iter()), [tr!("net-back", name = "Bernd")]);
        // somebody takes a place that the computer had from the beginning: nobody was away
        assert!(a.look([(3, Some("Cora".into()), false)].into_iter()).is_empty());
        assert_eq!(a.look([(3, None, true)].into_iter()), [tr!("net-left", name = "Cora")]);
    }
}
