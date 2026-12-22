//! A match: the state of every game that takes part in it, stepped together.
//! Each game's rules are a crate of their own (`wusel-game` is Settlers IV);
//! network play, savegames, replays and the client's sessions work on a
//! [`Match`] and need to know nothing about any of them.
//!
//! Adding a game: a field in [`Match`], a variant in [`Order`], a number in
//! [`GameId`], its files in [`Rulebook`], and an arm wherever the compiler asks.

pub mod files;
pub mod setup;

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use wusel_game::game::{Command, Game, MS_PER_TICK};
use wusel_game::rules::Rules;

/// The games, by the number that files and network messages use for them.
/// Never change a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum GameId {
    #[default]
    S4 = 0,
    S1 = 1,
    S2 = 2,
    S3 = 3,
}

impl GameId {
    /// In the order of their release.
    pub const ALL: [GameId; 4] = [GameId::S1, GameId::S2, GameId::S3, GameId::S4];

    pub fn from_number(n: u8) -> Option<GameId> {
        Self::ALL.into_iter().find(|&g| g as u8 == n)
    }

    /// This version has the game's rules.
    pub fn playable(self) -> bool {
        self == GameId::S4
    }

    pub fn title(self) -> &'static str {
        match self {
            GameId::S1 => "The Settlers",
            GameId::S2 => "The Settlers II",
            GameId::S3 => "The Settlers III",
            GameId::S4 => "The Settlers IV",
        }
    }
}

/// An order of a player (or, from player 0, of the game itself).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Order {
    S4(Command),
}

impl From<Command> for Order {
    fn from(c: Command) -> Order {
        Order::S4(c)
    }
}

/// What the rules read from the players' installations: needed to load a
/// match, never part of it.
#[derive(Clone, Default)]
pub struct Rulebook {
    pub s4: Option<Arc<Rules>>,
}

impl From<Arc<Rules>> for Rulebook {
    fn from(r: Arc<Rules>) -> Rulebook {
        Rulebook { s4: Some(r) }
    }
}

#[derive(Clone)]
pub struct Match {
    s4: Box<Game>,
}

impl From<Game> for Match {
    fn from(g: Game) -> Match {
        Match { s4: Box::new(g) }
    }
}

impl Match {
    /// The Settlers IV part, if that game takes part.
    pub fn s4(&self) -> Option<&Game> {
        Some(&self.s4)
    }

    pub fn s4_mut(&mut self) -> Option<&mut Game> {
        Some(&mut self.s4)
    }

    pub fn into_s4(self) -> Option<Game> {
        Some(*self.s4)
    }

    /// The games that take part.
    pub fn games(&self) -> Vec<GameId> {
        vec![GameId::S4]
    }

    /// Ticks since the match began.
    pub fn tick(&self) -> u32 {
        self.s4.tick
    }

    /// Length of a tick in milliseconds at normal speed.
    pub fn tick_ms(&self) -> u32 {
        MS_PER_TICK
    }

    /// Run one tick with everybody's orders (issuing player, order).
    pub fn step(&mut self, orders: &[(u8, Order)]) {
        let s4: Vec<(u8, Command)> = orders
            .iter()
            .map(|(p, o)| match o {
                Order::S4(c) => (*p, c.clone()),
            })
            .collect();
        self.s4.step(&s4);
    }

    /// Number of players (tribes, not people).
    pub fn players(&self) -> u8 {
        self.s4.players.len() as u8
    }

    /// The computer's level (1–3) if it plays for `player`, else 0.
    pub fn ai_level(&self, player: u8) -> u8 {
        self.s4.ai_level(player)
    }

    /// Let the computer play for `player` (level 1–3) or a person (0),
    /// before the match runs; afterwards it takes an order ([`Match::ai_order`]).
    pub fn set_ai(&mut self, player: u8, level: u8) {
        self.s4.set_ai(player, level);
    }

    /// The order that lets the computer play for `player` (level 1–3) or
    /// gives the seat back to a person (0).
    pub fn ai_order(&self, player: u8, level: u8) -> Order {
        Order::S4(Command::SetAi { player, level })
    }

    pub fn defeated(&self, player: u8) -> bool {
        self.s4.defeated(player)
    }

    /// Which player sits at this machine. Scripts ask for it; it is not part
    /// of the shared state and is lost with every state that is loaded.
    pub fn set_local_player(&mut self, player: u8) {
        self.s4.script.local_player = player;
    }

    /// Hash of the whole state: equal on every machine.
    pub fn state_hash(&self) -> u64 {
        self.s4.state_hash()
    }

    /// Hash of the tick and the random generator only: cheap enough for
    /// every second of a big match, and any difference reaches the generator
    /// soon.
    pub fn quick_hash(&self) -> u64 {
        let rng = bincode::serialize(&self.s4.rng).unwrap_or_default();
        fnv(0xcbf2_9ce4_8422_2325 ^ self.s4.tick as u64, &rng)
    }

    /// Hashes of the state's parts by name, to tell where two machines began
    /// to differ.
    pub fn part_hashes(&self) -> Vec<(&'static str, u64)> {
        fn h<T: Serialize>(name: &'static str, v: &T) -> (&'static str, u64) {
            (name, fnv(0xcbf2_9ce4_8422_2325, &bincode::serialize(v).unwrap_or_default()))
        }
        let g = &self.s4;
        vec![
            h("rng", &g.rng),
            h("world", &g.world),
            h("entities", &g.entities),
            h("scheduler", &g.sched),
            h("players", &g.players),
            h("requests", &g.requests),
            h("script", &g.script),
            h("military", &g.mil),
        ]
    }

    /// The state for other machines and replays of this very version (for
    /// savegames see the client's `savegame`): each game's number, length
    /// and state.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let s4 = bincode::serialize(&self.s4).expect("serialize game");
        out.push(GameId::S4 as u8);
        out.extend_from_slice(&(s4.len() as u64).to_le_bytes());
        out.extend_from_slice(&s4);
        out
    }

    pub fn from_bytes(b: &[u8], book: &Rulebook) -> Result<Match, String> {
        let mut s4 = None;
        let mut rest = b;
        while let Some((&id, r)) = rest.split_first() {
            let (len, r) = r.split_first_chunk::<8>().ok_or("the state is cut short")?;
            let len = usize::try_from(u64::from_le_bytes(*len)).map_err(|e| e.to_string())?;
            let (state, r) = r.split_at_checked(len).ok_or("the state is cut short")?;
            rest = r;
            match GameId::from_number(id) {
                Some(GameId::S4) => {
                    let rules = book.s4.clone().ok_or("the files of Settlers IV are missing")?;
                    let mut g: Game = bincode::deserialize(state).map_err(|e| format!("reading the state: {e}"))?;
                    g.rebuild_derived(rules);
                    s4 = Some(Box::new(g));
                }
                Some(game) => return Err(format!("this version cannot play {} yet", game.title())),
                None => return Err(format!("the match needs a game this version does not know ({id})")),
            }
        }
        Ok(Match { s4: s4.ok_or("the state is empty")? })
    }
}

fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small_match() -> Option<(Match, Rulebook)> {
        let d = wusel_formats::install::find()?;
        let rules = Arc::new(Rules::load(&d, false).unwrap());
        let map = wusel_formats::map::MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
        Some((Game::from_map(&map, rules.clone()).unwrap().into(), rules.into()))
    }

    /// A state written and read back is the same and runs on the same.
    #[test]
    fn bytes_and_back() {
        let Some((mut a, book)) = small_match() else { return };
        for _ in 0..50 {
            a.step(&[]);
        }
        let mut b = Match::from_bytes(&a.to_bytes(), &book).unwrap();
        assert_eq!(a.state_hash(), b.state_hash());
        let order = [(1, Order::from(Command::Wander { player: 1, on: true }))];
        a.step(&order);
        b.step(&order);
        for _ in 0..200 {
            a.step(&[]);
            b.step(&[]);
        }
        assert_eq!((a.tick(), a.state_hash(), a.quick_hash()), (251, b.state_hash(), b.quick_hash()));
        assert_eq!(a.part_hashes(), b.part_hashes());
    }

    /// Damaged states, unknown games and missing files are errors, never
    /// panics: these bytes come from the network.
    #[test]
    fn bad_bytes_are_refused() {
        let Some((m, book)) = small_match() else { return };
        let b = m.to_bytes();
        assert!(Match::from_bytes(&[], &book).is_err());
        assert!(Match::from_bytes(&b[..5], &book).is_err());
        assert!(Match::from_bytes(&b[..b.len() - 1], &book).is_err());
        let e = Match::from_bytes(&b, &Rulebook::default()).err().unwrap();
        assert!(e.contains("Settlers IV"), "{e}");
        let mut unknown = b.clone();
        unknown[0] = 250;
        assert!(Match::from_bytes(&unknown, &book).err().unwrap().contains("250"));
        let mut huge = b;
        huge[1..9].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(Match::from_bytes(&huge, &book).is_err());
    }
}
