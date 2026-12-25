// SPDX-License-Identifier: MIT OR Apache-2.0

//! Everything that can happen to a cup as plain data: a server writes down what it has let through
//! and gets the same cup out of it again.

use crate::{Cup, Entry, Game, No, Refused, Rules, Who};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    /// Other rules, before the beginning.
    Rules(Box<Rules>),
    /// It begins at this time ([`Cup::starts`]).
    Starts(i64),
    SignUp(Entry),
    /// A place in the draw for somebody; `None`: by lot.
    Seed {
        who: Who,
        seed: Option<u16>,
    },
    Here {
        who: Who,
        here: bool,
    },
    Leave {
        who: Who,
    },
    Begin,
    Call {
        no: No,
    },
    Come {
        no: No,
        side: u8,
        here: bool,
    },
    Choose {
        no: No,
        side: u8,
        name: String,
    },
    /// Chance chooses for whoever has not.
    ChooseFor {
        no: No,
    },
    Say {
        no: No,
        side: u8,
        winner: Option<u8>,
    },
    Report {
        no: No,
        game: Game,
    },
    GiveUp {
        no: No,
        gone: [bool; 2],
    },
    Correct {
        no: No,
        games: Vec<Game>,
        gone: [bool; 2],
    },
}

/// An event and when it was (seconds).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Noted {
    pub at: i64,
    pub event: Event,
}

impl Cup {
    /// Something happens. If it is refused, nothing has changed.
    pub fn apply(&mut self, event: Event, now: i64) -> Result<(), Refused> {
        match event {
            Event::Rules(_) | Event::Starts(_) | Event::Seed { .. } if self.has_begun() => return Err(Refused::Begun),
            Event::Rules(rules) => self.rules = *rules,
            Event::Starts(at) => self.starts = at,
            Event::SignUp(e) => return self.sign_up(e).map(|_| ()),
            Event::Seed { who, seed } => self.entries.get_mut(usize::from(who)).ok_or(Refused::Unknown)?.seed = seed,
            Event::Here { who, here } => return self.here(who, here, now),
            Event::Leave { who } => return self.leave(who),
            Event::Begin => return self.begin(),
            Event::Call { no } => return self.call(no, now),
            Event::Come { no, side, here } => return self.come(no, side, here, now),
            Event::Choose { no, side, name } => return self.choose(no, side, &name, now),
            Event::ChooseFor { no } => {
                self.can_play(no)?;
                self.choose_for(no, now);
            }
            Event::Say { no, side, winner } => return self.say(no, side, winner, now).map(|_| ()),
            Event::Report { no, game } => return self.report(no, game, now),
            Event::GiveUp { no, gone } => return self.give_up(no, gone),
            Event::Correct { no, games, gone } => return self.correct(no, games, gone, now),
        }
        Ok(())
    }

    /// May somebody who takes part do that themselves? Everything else is for whoever runs the cup;
    /// who may sign up is for them to say as well.
    pub fn may(&self, who: Who, event: &Event) -> bool {
        let own = |no: No, side: u8| self.side_of(no, who) == Some(side);
        match *event {
            Event::Here { who: w, .. } | Event::Leave { who: w } => w == who,
            Event::Come { no, side, .. } | Event::Choose { no, side, .. } | Event::Say { no, side, .. } => own(no, side),
            Event::GiveUp { no, gone } => gone == [true, false] && own(no, 0) || gone == [false, true] && own(no, 1),
            _ => false,
        }
    }

    /// Does what is due by the clock, and says what that was: the cup begins, chance chooses for
    /// whoever is too slow, whoever has not come has lost. To be asked now and then; who is called
    /// when is for whoever runs the cup to say ([`Cup::ready`]).
    pub fn pass(&mut self, now: i64) -> Vec<Event> {
        let mut due = Vec::new();
        if !self.has_begun() && self.starts > 0 && now >= self.starts {
            due.push(Event::Begin);
        }
        due.extend(self.late(now).into_iter().map(|(no, gone)| Event::GiveUp { no, gone }));
        due.extend(self.slow(now).into_iter().map(|no| Event::ChooseFor { no }));
        due.retain(|e| self.apply(e.clone(), now).is_ok());
        due
    }

    /// The same cup again out of what was written down. Whatever does not fit is left out.
    pub fn replay(mut self, log: impl IntoIterator<Item = Noted>) -> Cup {
        for n in log {
            let _ = self.apply(n.event, n.at);
        }
        self
    }
}
