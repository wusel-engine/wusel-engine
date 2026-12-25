// SPDX-License-Identifier: GPL-3.0-or-later

//! Tournaments, called cups here: who plays whom, what a result means for everybody after it, who
//! chooses which map, and where everything is in the picture of the bracket. No game, no network,
//! no clock and no drawing: whoever keeps a cup tells it what has happened and what time it is.
//!
//! A [`Cup`] begins with [`Rules`] and with people who sign up ([`Cup::sign_up`]). [`Cup::begin`]
//! draws it: from then on every [`Duel`] is there, also those whose sides are not known yet, and a
//! duel keeps its number for good. A duel has one game or several ([`Best`]); [`Cup::report`] says
//! who won one. [`Cup::now`] is how a duel stands. What a result changes later is worked out anew
//! every time, so a wrong one can be put right ([`Cup::correct`]).
//!
//! The same cup is the same everywhere: it is whole numbers and one number of chance, and as text
//! (serde) it is what a host saves and what the others of a room get. What comes from outside is
//! checked when it is read.
#![forbid(unsafe_code)]

pub mod board;
pub mod choose;
mod draw;
mod lot;
pub mod rules;
mod settle;
mod table;

pub use lot::mix;
pub use rules::{Best, Format, MOST, Problem, Rules, Seeding};
pub use settle::{End, Side, Stand};
pub use table::{Place, Row};

use serde::{Deserialize, Serialize};

/// Who takes part: the place in [`Cup::entries`].
pub type Who = u16;
/// A duel: its place in [`Cup::duels`].
pub type No = u16;

/// Somebody of a side.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub name: String,
    /// What a service or a machine knows them by. Empty: only the name.
    pub id: String,
    pub portrait: String,
}

/// Who takes part: one person or a team.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    /// Of the team; empty: that of the first person.
    pub name: String,
    pub people: Vec<Person>,
    /// 1 is the best.
    pub seed: Option<u16>,
    /// Has said to be there ([`Rules::check`]).
    pub here: bool,
    /// Plays no more.
    pub out: bool,
}

impl Entry {
    pub fn one(name: &str, id: &str) -> Entry {
        let person = Person { name: name.into(), id: id.into(), portrait: String::new() };
        Entry { people: vec![person], ..Entry::default() }
    }

    pub fn shown(&self) -> &str {
        if self.name.is_empty() { self.people.first().map_or("", |p| &p.name) } else { &self.name }
    }
}

/// Where a side of a duel comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    Entry(Who),
    Winner(No),
    Loser(No),
    /// From a group: 0 is its best.
    Group {
        group: u8,
        place: u8,
    },
    /// From the table of all: 0 is the best.
    Table(u8),
    /// Found when the round before is over.
    Later,
    /// Nobody: the other side goes on without playing.
    Nobody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Part {
    Group(u8),
    Swiss,
    /// The bracket; with two of them that of who has not lost yet.
    Upper,
    /// Of who has lost once.
    Lower,
    /// The best of both.
    Final,
    /// For the third place.
    Third,
}

impl Part {
    /// Has a table instead of a bracket.
    pub fn is_table(self) -> bool {
        matches!(self, Part::Group(_) | Part::Swiss)
    }
}

/// One game of a duel.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Game {
    /// Which side has won; `None`: neither.
    pub winner: Option<u8>,
    pub map: String,
    /// What it can be watched again by.
    pub replay: String,
    pub seconds: u32,
}

/// Two sides, and what has happened between them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Duel {
    pub part: Part,
    /// From 0, within its part.
    pub round: u8,
    /// From above, within its round.
    pub spot: u16,
    pub sides: [Source; 2],
    pub best: u8,
    /// Only played if this side has won that one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only: Option<(No, u8)>,
    /// The second side begins to choose.
    #[serde(default, skip_serializing_if = "is_not")]
    pub turned: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub games: Vec<Game>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picks: Vec<choose::Pick>,
    /// Has not come, or has given up.
    #[serde(default, skip_serializing_if = "are_not")]
    pub gone: [bool; 2],
    /// Is there and could begin.
    #[serde(default, skip_serializing_if = "are_not")]
    pub here: [bool; 2],
    /// When both were asked to come (seconds; 0: not yet).
    #[serde(default, skip_serializing_if = "is_null")]
    pub called: i64,
    /// What each side says about the next game, where nobody else knows it.
    #[serde(default, skip_serializing_if = "say_nothing")]
    pub said: [Option<Said>; 2],
}

fn is_not(b: &bool) -> bool {
    !b
}
fn are_not(b: &[bool; 2]) -> bool {
    *b == [false; 2]
}
fn is_null(n: &i64) -> bool {
    *n == 0
}
fn say_nothing(s: &[Option<Said>; 2]) -> bool {
    *s == [None; 2]
}

/// Who has won, as a side tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    pub winner: Option<u8>,
}

impl Duel {
    pub(crate) fn new(part: Part, round: u8, spot: u16, sides: [Source; 2], best: u8) -> Duel {
        Duel {
            part,
            round,
            spot,
            sides,
            best,
            only: None,
            turned: false,
            games: Vec::new(),
            picks: Vec::new(),
            gone: [false; 2],
            here: [false; 2],
            called: 0,
            said: [None; 2],
        }
    }

    /// Games won by each side.
    pub fn score(&self) -> [u8; 2] {
        [0, 1].map(|n| self.games.iter().filter(|g| g.winner == Some(n)).count() as u8)
    }

    /// Something has happened here that belongs to these two sides.
    pub fn has_begun(&self) -> bool {
        !self.games.is_empty() || !self.picks.is_empty() || self.gone != [false; 2] || self.called != 0
    }

    fn clear(&mut self) {
        (self.games, self.picks, self.gone, self.here) = (Vec::new(), Vec::new(), [false; 2], [false; 2]);
        (self.called, self.said) = (0, [None; 2]);
    }
}

/// What was reported does not fit the cup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// There is no such duel, side or person.
    Unknown,
    /// The two sides are not known yet, or it is decided already.
    NotNow,
    /// The cup has begun (or has not).
    Begun,
    /// There is no room for more.
    Full,
    /// The two sides say different things: somebody has to decide.
    Different,
    /// That cannot be chosen (now, or by them).
    Choice,
    Rules(Problem),
}

/// A tournament.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Stored")]
pub struct Cup {
    pub name: String,
    pub rules: Rules,
    pub entries: Vec<Entry>,
    /// Chance of this cup.
    pub seed: u64,
    /// How everybody was put into the draw, the best first. Empty: it has not begun.
    pub order: Vec<Who>,
    pub duels: Vec<Duel>,
    /// Worked out from all others, by duel.
    #[serde(skip)]
    pub(crate) stands: Vec<Stand>,
}

/// As it is written down.
#[derive(Deserialize)]
struct Stored {
    #[serde(default)]
    name: String,
    #[serde(default)]
    rules: Rules,
    #[serde(default)]
    entries: Vec<Entry>,
    #[serde(default)]
    seed: u64,
    #[serde(default)]
    order: Vec<Who>,
    #[serde(default)]
    duels: Vec<Duel>,
}

impl TryFrom<Stored> for Cup {
    type Error = &'static str;

    fn try_from(s: Stored) -> Result<Cup, &'static str> {
        let people = s.entries.len();
        if people > MOST || s.order.len() > people || s.duels.len() > MOST * MOST * 2 {
            return Err("too many take part in this cup");
        }
        if s.order.iter().any(|w| usize::from(*w) >= people) || !s.order.is_empty() && s.rules.problem(s.order.len()).is_some() {
            return Err("a cup with rules that cannot be");
        }
        for (n, d) in s.duels.iter().enumerate() {
            let before = |k: No| usize::from(k) < n;
            let fits = |s: &Source| match *s {
                Source::Entry(w) => usize::from(w) < people,
                Source::Winner(k) | Source::Loser(k) => before(k),
                _ => true,
            };
            let picks = d.picks.iter().all(|p| p.side.is_none_or(|s| s < 2));
            let games = d.games.iter().all(|g| g.winner.is_none_or(|s| s < 2)) && d.games.len() <= 100;
            if !d.sides.iter().all(fits) || !d.only.is_none_or(|o| before(o.0) && o.1 < 2) || !picks || !games || d.best % 2 == 0 {
                return Err("a cup whose duels do not fit together");
            }
        }
        // (the rounds of a table lie one after the other, all equally long)
        let table: Vec<(usize, &Duel)> = s.duels.iter().enumerate().filter(|(_, d)| d.part == Part::Swiss).collect();
        let wide = table.iter().filter(|(_, d)| d.round == 0).count();
        if table.iter().enumerate().any(|(k, (n, d))| *n != table[0].0 + k || usize::from(d.round) * wide + usize::from(d.spot) != k) {
            return Err("a cup whose rounds do not fit together");
        }
        let mut cup = Cup { name: s.name, rules: s.rules, entries: s.entries, seed: s.seed, order: s.order, duels: s.duels, stands: Vec::new() };
        cup.settle();
        Ok(cup)
    }
}

impl Cup {
    pub fn new(name: &str, rules: Rules, seed: u64) -> Cup {
        Cup { name: name.into(), rules, entries: Vec::new(), seed, order: Vec::new(), duels: Vec::new(), stands: Vec::new() }
    }

    pub fn has_begun(&self) -> bool {
        !self.order.is_empty()
    }

    pub fn sign_up(&mut self, e: Entry) -> Result<Who, Refused> {
        if self.has_begun() {
            return Err(Refused::Begun);
        }
        if self.entries.len() >= MOST {
            return Err(Refused::Full);
        }
        self.entries.push(e);
        Ok((self.entries.len() - 1) as Who)
    }

    /// Before the beginning somebody is simply not there any more, and the numbers of those behind
    /// change; later they have lost whatever they have not played yet.
    pub fn leave(&mut self, who: Who) -> Result<(), Refused> {
        let at = usize::from(who);
        if at >= self.entries.len() {
            return Err(Refused::Unknown);
        }
        if self.has_begun() {
            self.entries[at].out = true;
            self.settle();
        } else {
            self.entries.remove(at);
        }
        Ok(())
    }

    /// Those who would be in the draw now.
    pub fn there(&self) -> Vec<Who> {
        let there = |e: &Entry| !e.out && (e.here || !self.rules.check);
        (0..self.entries.len()).filter(|n| there(&self.entries[*n])).map(|n| n as Who).collect()
    }

    /// The draw. Whoever is not there is out.
    pub fn begin(&mut self) -> Result<(), Refused> {
        if self.has_begun() {
            return Err(Refused::Begun);
        }
        let mut order = self.there();
        if let Some(p) = self.rules.problem(order.len()) {
            return Err(Refused::Rules(p));
        }
        if self.rules.seeding != Seeding::Order {
            lot::Lot::new(self.seed, 0xd4a3).shuffle(&mut order);
        }
        if self.rules.seeding == Seeding::Seeds {
            order.sort_by_key(|w| self.entries[usize::from(*w)].seed.unwrap_or(u16::MAX));
        }
        for n in 0..self.entries.len() {
            self.entries[n].out = !order.contains(&(n as Who));
        }
        self.duels = draw::draw(&self.rules, &order, self.seed);
        self.order = order;
        self.settle();
        Ok(())
    }

    pub fn duel(&self, no: No) -> Option<&Duel> {
        self.duels.get(usize::from(no))
    }

    /// How a duel stands: who its sides are, and what has come out of it.
    pub fn now(&self, no: No) -> Stand {
        self.stands.get(usize::from(no)).copied().unwrap_or_default()
    }

    /// Who is on this side of a duel, if that is known.
    pub fn who(&self, no: No, side: u8) -> Option<Who> {
        match self.now(no).sides.get(usize::from(side)) {
            Some(Side::Is(w)) => Some(*w),
            _ => None,
        }
    }

    pub fn side_of(&self, no: No, who: Who) -> Option<u8> {
        (0..2).find(|s| self.who(no, *s) == Some(who))
    }

    fn can_play(&self, no: No) -> Result<usize, Refused> {
        let at = usize::from(no);
        match self.stands.get(at) {
            None => Err(Refused::Unknown),
            Some(s) if matches!(s.end, End::Ready | End::Running) => Ok(at),
            _ => Err(Refused::NotNow),
        }
    }

    /// Both sides are asked to come.
    pub fn call(&mut self, no: No, now: i64) -> Result<(), Refused> {
        let at = self.can_play(no)?;
        if self.duels[at].called == 0 {
            self.duels[at].called = now.max(1);
        }
        self.chance(no);
        Ok(())
    }

    /// A side is there, or has gone away again.
    pub fn come(&mut self, no: No, side: u8, here: bool) -> Result<(), Refused> {
        let at = self.can_play(no)?;
        *self.duels[at].here.get_mut(usize::from(side)).ok_or(Refused::Unknown)? = here;
        Ok(())
    }

    /// Duels that were called and whose time to come is over, and who was not there.
    pub fn late(&self, now: i64) -> Vec<(No, [bool; 2])> {
        let wait = i64::from(self.rules.wait);
        let late = |n: &usize| {
            let d = &self.duels[*n];
            wait > 0 && d.called > 0 && now - d.called >= wait && d.games.is_empty() && d.here != [true; 2] && self.can_play(*n as No).is_ok()
        };
        (0..self.duels.len()).filter(late).map(|n| (n as No, self.duels[n].here.map(|h| !h))).collect()
    }

    /// These sides have not come or have given up: the other one has won, or nobody.
    pub fn give_up(&mut self, no: No, gone: [bool; 2]) -> Result<(), Refused> {
        let at = self.can_play(no)?;
        let d = &mut self.duels[at];
        d.gone = [0, 1].map(|n| d.gone[n] || gone[n]);
        self.settle();
        Ok(())
    }

    /// A game is over. Without a map it was played on the one that was chosen for it.
    pub fn report(&mut self, no: No, mut game: Game) -> Result<(), Refused> {
        let at = self.can_play(no)?;
        if game.winner.is_some_and(|w| w > 1) {
            return Err(Refused::Unknown);
        }
        if game.map.is_empty() {
            game.map = self.deal(no).map.unwrap_or_default();
        }
        self.duels[at].games.push(game);
        self.duels[at].said = [None; 2];
        self.settle();
        self.chance(no);
        Ok(())
    }

    /// What one side says about the game that is over. It counts when the other one says the same
    /// (`true`); if not, somebody has to decide with [`Cup::report`].
    pub fn say(&mut self, no: No, side: u8, winner: Option<u8>) -> Result<bool, Refused> {
        let at = self.can_play(no)?;
        if side > 1 || winner.is_some_and(|w| w > 1) {
            return Err(Refused::Unknown);
        }
        self.duels[at].said[usize::from(side)] = Some(Said { winner });
        match self.duels[at].said {
            [Some(a), Some(b)] if a == b => self.report(no, Game { winner, ..Game::default() }).map(|()| true),
            [Some(_), Some(_)] => Err(Refused::Different),
            _ => Ok(false),
        }
    }

    /// Put a result right. Whatever later duels have already played with somebody who does not
    /// belong there now is gone: ask [`Cup::would_clear`] before.
    pub fn correct(&mut self, no: No, games: Vec<Game>, gone: [bool; 2]) -> Result<(), Refused> {
        let at = usize::from(no);
        if at >= self.duels.len() || games.iter().any(|g| g.winner.is_some_and(|w| w > 1)) {
            return Err(Refused::Unknown);
        }
        if !matches!(self.now(no).sides, [Side::Is(_), Side::Is(_)]) {
            return Err(Refused::NotNow);
        }
        (self.duels[at].games, self.duels[at].gone, self.duels[at].said) = (games, gone, [None; 2]);
        self.settle();
        Ok(())
    }

    /// Duels that would have to be played again after this correction.
    pub fn would_clear(&self, no: No, games: Vec<Game>, gone: [bool; 2]) -> Vec<No> {
        let mut then = self.clone();
        if then.correct(no, games, gone).is_err() {
            return Vec::new();
        }
        let begun = |c: &Cup, n: usize| c.duels[n].has_begun();
        (0..self.duels.len()).filter(|n| begun(self, *n) && !begun(&then, *n) && *n != usize::from(no)).map(|n| n as No).collect()
    }

    /// Duels that can be played now, those that are played or called first, then by round. Nobody is
    /// in two of them.
    pub fn ready(&self) -> Vec<No> {
        let mut all: Vec<No> = (0..self.duels.len() as No).filter(|n| self.can_play(*n).is_ok()).collect();
        all.sort_by_key(|n| {
            let d = &self.duels[usize::from(*n)];
            (!d.has_begun(), d.called == 0, d.called, self.turn_of(d), d.spot)
        });
        let mut busy = Vec::new();
        all.retain(|n| {
            let who = [0, 1].map(|s| self.who(*n, s));
            let free = who.iter().all(|w| !busy.contains(w));
            busy.extend(who);
            free
        });
        all
    }

    /// About when a duel comes: rounds of different parts side by side.
    pub(crate) fn turn_of(&self, d: &Duel) -> (u8, u8) {
        match d.part {
            Part::Group(_) | Part::Swiss => (0, d.round),
            Part::Upper if self.duels.last().is_some_and(|l| l.part == Part::Final) => (1, if d.round == 0 { 0 } else { d.round * 2 - 1 }),
            Part::Upper => (1, d.round),
            Part::Lower => (1, d.round + 1),
            Part::Third => (2, 0),
            Part::Final => (3, d.round),
        }
    }

    /// The duels of somebody that are known, in the order in which they come.
    pub fn way(&self, who: Who) -> Vec<No> {
        let mut all: Vec<No> = (0..self.duels.len() as No).filter(|n| self.side_of(*n, who).is_some() && !matches!(self.now(*n).end, End::Free(_) | End::Void)).collect();
        all.sort_by_key(|n| self.turn_of(&self.duels[usize::from(*n)]));
        all
    }

    /// The next duel of somebody: the one they can play, or the one where they wait for somebody.
    pub fn next_of(&self, who: Who) -> Option<No> {
        let way = self.way(who);
        let open = |n: &&No| matches!(self.now(**n).end, End::Ready | End::Running);
        let ready = self.ready().into_iter().find(|n| way.contains(n));
        ready.or_else(|| way.iter().find(open).copied()).or_else(|| way.iter().find(|n| self.now(**n).end == End::Open).copied())
    }

    /// Everything that will be played is played.
    pub fn is_over(&self) -> bool {
        self.has_begun() && self.stands.iter().all(|s| s.end.is_over())
    }

    /// Duels that are played: those that are over, and all of them (without those nobody needs).
    pub fn progress(&self) -> (usize, usize) {
        let all = self.stands.iter().filter(|s| !matches!(s.end, End::Free(_) | End::Void | End::Nobody) && !s.sides.contains(&Side::Nobody));
        all.fold((0, 0), |(over, all), s| (over + usize::from(s.end.is_over()), all + 1))
    }

    pub fn champion(&self) -> Option<Who> {
        self.is_over().then(|| self.places().into_iter().find(|p| p.from == 1 && p.to == 1).map(|p| p.who)).flatten()
    }
}
