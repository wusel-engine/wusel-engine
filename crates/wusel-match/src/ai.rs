//! Computer players.
//!
//! A computer player is a player like any other: it looks at the match and
//! gives the orders a person could give. It runs on one machine only, the
//! host's, and its orders travel to the others like everybody's. So it may
//! think as it likes (floating point, threads, scripts, other programs), it can
//! never make two machines differ, replays need nothing of it, and only the
//! host has to have it.
//!
//! # Adding one
//!
//! Implement [`Ai`] (what the lobby shows and offers) and [`Brain`] (one of its
//! players in a running match), and [`register`] it when the program starts.
//! Everything else follows from [`About`]: people can choose it for every tribe
//! in [`About::tribes`], at each of its levels.
//!
//! ```
//! use wusel_match::ai::{self, About, Ai, Brain, Seat};
//! use wusel_match::{GameId, Match, Order};
//!
//! struct Lazy(About);
//! struct LazyBrain;
//!
//! impl Ai for Lazy {
//!     fn about(&self) -> &About {
//!         &self.0
//!     }
//!     fn begin(&self, _seat: Seat, _m: &Match, _memory: Option<&[u8]>) -> Box<dyn Brain> {
//!         Box::new(LazyBrain)
//!     }
//! }
//!
//! impl Brain for LazyBrain {
//!     fn think(&mut self, _m: &Match) -> Vec<Order> {
//!         Vec::new() // tomorrow, maybe
//!     }
//! }
//!
//! ai::register(Lazy(About {
//!     id: "lazy".into(),
//!     name: "Lazy".into(),
//!     author: "Somebody".into(),
//!     text: "Does nothing at all.".into(),
//!     tribes: ai::tribes_of(&[GameId::S2]),
//!     levels: vec!["normal".into()],
//!     original: false,
//! }));
//! assert!(ai::for_tribe(ai::tribes_of(&[GameId::S2])[0]).iter().any(|a| a.about().id == "lazy"));
//! ```

use crate::setup::Tribe;
use crate::{GameId, Match, Order};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock, RwLock};

/// The computer player of Settlers IV. It is part of that game's rules: every
/// machine runs it, and old savegames contain it.
pub const S4_OWN: &str = "s4";

/// Which computer player has a seat, and how well it plays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Computer {
    /// [`About::id`].
    pub ai: String,
    /// From 1 to the number of [`About::levels`].
    pub level: u8,
}

/// A kind of computer player, as the lobby shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct About {
    /// Short and for ever: savegames and replays name it.
    pub id: String,
    pub name: String,
    pub author: String,
    /// A sentence about how it plays. (The client may have translations of
    /// this and the name.)
    pub text: String,
    /// The tribes it can play. It never gets another one.
    pub tribes: Vec<Tribe>,
    /// Its levels from weak to strong, at least one. The client translates
    /// "easy", "normal" and "hard".
    pub levels: Vec<String>,
    /// It plays like the one of the original game (the Vanilla choice).
    pub original: bool,
}

impl About {
    pub fn plays(&self, tribe: Tribe) -> bool {
        self.tribes.contains(&tribe)
    }
}

/// The seat a [`Brain`] plays for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seat {
    pub player: u8,
    pub level: u8,
    /// Different for every match and seat, the same when a match is started
    /// again or loaded.
    pub seed: u64,
}

pub trait Ai: Send + Sync {
    fn about(&self) -> &About;

    /// Sit down in a match, which may have been running for hours: in place
    /// of somebody who has left, or after the host has changed. `memory` is
    /// what a brain of the same kind left in a savegame ([`Brain::memory`]).
    fn begin(&self, seat: Seat, m: &Match, memory: Option<&[u8]>) -> Box<dyn Brain>;
}

/// One computer player in one match.
pub trait Brain: Send {
    /// Called after every tick, 14 to 20 times a second: spread out what takes
    /// long. The orders count as the player's own; the rules check them as
    /// they check everybody's. What has happened: [`Match::s2_news`],
    /// [`Match::s3_news`].
    fn think(&mut self, m: &Match) -> Vec<Order>;

    /// What it wants to find again when a savegame is loaded. It has to do
    /// without if there is none.
    fn memory(&self) -> Vec<u8> {
        Vec::new()
    }
}

/// All tribes of these games that people can play, for [`About::tribes`].
pub fn tribes_of(games: &[GameId]) -> Vec<Tribe> {
    games.iter().flat_map(|&game| game.tribes().iter().map(move |&number| Tribe { game, number })).collect()
}

/// Seats as text, for tests and the command line: `"3:2,4:lazy:1"` puts the
/// tribe's usual computer player on seat 3 at level 2 and the one called
/// `lazy` on seat 4 at level 1. What cannot be is left out.
pub fn seats_from_text(text: &str, m: &Match) -> Vec<(u8, Computer)> {
    let one = |seat: &str| {
        let mut parts = seat.trim().split(':');
        let player: u8 = parts.next()?.parse().ok()?;
        let (ai, level) = match (parts.next()?, parts.next()) {
            (level, None) => (stand_in(m.tribe(player))?.ai, level),
            (ai, Some(level)) => (ai.to_owned(), level),
        };
        let level = level.parse().ok()?;
        let fits = get(&ai).is_some_and(|a| a.about().plays(m.tribe(player)) && (1..=a.about().levels.len()).contains(&usize::from(level)));
        (fits && (1..=m.players()).contains(&player)).then_some((player, Computer { ai, level }))
    };
    text.split(',').filter_map(one).collect()
}

type List = RwLock<Vec<Arc<dyn Ai>>>;

fn list() -> &'static List {
    static LIST: OnceLock<List> = OnceLock::new();
    LIST.get_or_init(|| RwLock::new(vec![Arc::new(S4Own::new())]))
}

/// Add a computer player for everybody to choose. One with the same id is
/// replaced.
pub fn register(ai: impl Ai + 'static) {
    debug_assert!(!ai.about().levels.is_empty(), "an AI needs a level");
    let mut list = list().write().unwrap_or_else(|e| e.into_inner());
    let new: Arc<dyn Ai> = Arc::new(ai);
    match list.iter_mut().find(|a| a.about().id == new.about().id) {
        Some(old) => *old = new,
        None => list.push(new),
    }
}

/// In the order in which they were registered.
pub fn all() -> Vec<Arc<dyn Ai>> {
    list().read().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn get(id: &str) -> Option<Arc<dyn Ai>> {
    all().into_iter().find(|a| a.about().id == id)
}

/// Those that can play this tribe.
pub fn for_tribe(tribe: Tribe) -> Vec<Arc<dyn Ai>> {
    all().into_iter().filter(|a| a.about().plays(tribe)).collect()
}

/// Who plays on for somebody who has left: the first that can, at its middle
/// level.
pub fn stand_in(tribe: Tribe) -> Option<Computer> {
    let ai = for_tribe(tribe).into_iter().next()?;
    let about = ai.about();
    Some(Computer { ai: about.id.clone(), level: about.levels.len().div_ceil(2) as u8 })
}

/// The computer players that this machine runs: all of a match if it is the
/// host's or the only one, else none.
#[derive(Default)]
pub struct Crew {
    seats: BTreeMap<u8, (Computer, Box<dyn Brain>)>,
    kept: Kept,
}

/// What a savegame has of a crew.
#[derive(Default, Clone, Serialize, Deserialize)]
struct Kept {
    /// By player, until they sit down.
    memories: BTreeMap<u8, (Computer, Vec<u8>)>,
    /// The orders of the last tick, which have not run yet.
    orders: Vec<(u8, Order)>,
    /// Of the match, from its state when the first of them sat down.
    seed: Option<u64>,
}

impl Crew {
    /// After every tick: what all of them order, with the player who does.
    pub fn think(&mut self, m: &Match) -> Vec<(u8, Order)> {
        let mut orders = Vec::new();
        if self.seats.is_empty() {
            // just loaded: they wait since the game was saved
            orders.append(&mut self.kept.orders);
        }
        for player in 1..=m.players() {
            let Some(computer) = m.guest_computer(player).filter(|_| !m.defeated(player)) else {
                self.seats.remove(&player);
                continue;
            };
            if self.seats.get(&player).is_none_or(|(sits, _)| sits != computer) {
                let brain = self.sit_down(player, computer, m);
                self.seats.insert(player, (computer.clone(), brain));
            }
            if let Some((_, brain)) = self.seats.get_mut(&player) {
                orders.extend(brain.think(m).into_iter().map(|o| (player, o)));
            }
        }
        self.kept.orders.clone_from(&orders);
        orders
    }

    fn sit_down(&mut self, player: u8, computer: &Computer, m: &Match) -> Box<dyn Brain> {
        let memory = self.kept.memories.remove(&player).filter(|(of, _)| of == computer).map(|(_, bytes)| bytes);
        let of_match = *self.kept.seed.get_or_insert_with(|| m.state_hash());
        let seed = (of_match ^ u64::from(player)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let seat = Seat { player, level: computer.level, seed };
        if let Some(ai) = get(&computer.ai) {
            return ai.begin(seat, m, memory.as_deref());
        }
        // The new host after a change may lack the old one's.
        let other = stand_in(m.tribe(player)).filter(|c| c.ai != S4_OWN);
        log::warn!("player {player}: no computer player \"{}\" here, {other:?} plays instead", computer.ai);
        match other.and_then(|c| Some((get(&c.ai)?, c.level))) {
            Some((ai, level)) => ai.begin(Seat { level, ..seat }, m, None),
            None => Box::new(Asleep),
        }
    }

    /// What the brains want to keep, for a savegame.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut kept = self.kept.clone();
        kept.memories.extend(self.seats.iter().map(|(&player, (computer, brain))| (player, (computer.clone(), brain.memory()))));
        bincode::serialize(&kept).unwrap_or_default()
    }

    /// The crew of a savegame. A damaged one begins without memories.
    pub fn from_bytes(b: &[u8]) -> Crew {
        Crew { seats: BTreeMap::new(), kept: bincode::deserialize(b).unwrap_or_default() }
    }
}

/// Plays nothing: nobody here can play the tribe.
struct Asleep;

impl Brain for Asleep {
    fn think(&mut self, _m: &Match) -> Vec<Order> {
        Vec::new()
    }
}

struct S4Own(About);

impl S4Own {
    fn new() -> S4Own {
        S4Own(About {
            id: S4_OWN.into(),
            name: "Settlers IV".into(),
            author: "Wusel Engine".into(),
            text: "Plays like the computer in the original game.".into(),
            // the Dark Tribe too, where a map has it
            tribes: (0..5).map(|number| Tribe { game: GameId::S4, number }).collect(),
            levels: ["easy", "normal", "hard"].map(String::from).to_vec(),
            original: true,
        })
    }
}

impl Ai for S4Own {
    fn about(&self) -> &About {
        &self.0
    }

    /// Never called: the rules run it.
    fn begin(&self, _seat: Seat, _m: &Match, _memory: Option<&[u8]>) -> Box<dyn Brain> {
        Box::new(Asleep)
    }
}
