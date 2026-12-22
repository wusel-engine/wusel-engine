//! A match: the state of every game that takes part in it, stepped together.
//! Each game's rules are a crate of their own (`wusel-game` is Settlers IV,
//! `wusel-s2` and `wusel-s3` are the two before it); network play,
//! savegames, replays and the client's sessions work on a [`Match`] and need
//! to know nothing about any of them.
//!
//! Adding a game: a variant in `Part` and in [`Order`], a number in
//! [`GameId`], its files in [`Rulebook`], and an arm wherever the compiler asks.
//! So far one game plays alone; matches between games come later.

pub mod files;
pub mod setup;

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use wusel_game::game::{Command as S4Command, Game, MS_PER_TICK};
use wusel_game::rules::Rules;
use wusel_s2::{State as S2, commands::Command as S2Command};
use wusel_s3::{command::Command as S3Command, state::State as S3};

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
        matches!(self, GameId::S2 | GameId::S3 | GameId::S4)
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
    S4(S4Command),
    S2(S2Command),
    S3(S3Command),
}

impl From<S4Command> for Order {
    fn from(c: S4Command) -> Order {
        Order::S4(c)
    }
}

impl From<S2Command> for Order {
    fn from(c: S2Command) -> Order {
        Order::S2(c)
    }
}

impl From<S3Command> for Order {
    fn from(c: S3Command) -> Order {
        Order::S3(c)
    }
}

/// What the rules read from the players' installations: needed to load a
/// match, never part of it. The rules of Settlers II and III bring everything
/// they need along.
#[derive(Clone, Default)]
pub struct Rulebook {
    pub s4: Option<Arc<Rules>>,
}

impl From<Arc<Rules>> for Rulebook {
    fn from(r: Arc<Rules>) -> Rulebook {
        Rulebook { s4: Some(r) }
    }
}

/// Players count from 1 here (0 is the game itself), but from 0 in the rules of
/// Settlers II and III.
#[derive(Clone)]
pub struct Match {
    part: Part,
    /// Everybody's colour, a number of [`setup::COLORS`]; empty: by player
    /// number. No rule asks for it.
    colors: Vec<u8>,
}

#[derive(Clone)]
enum Part {
    S4(Box<Game>),
    S2(Box<S2>),
    S3(Box<S3>),
}

impl From<Game> for Match {
    fn from(g: Game) -> Match {
        Match { part: Part::S4(Box::new(g)), colors: Vec::new() }
    }
}

impl From<S2> for Match {
    fn from(g: S2) -> Match {
        Match { part: Part::S2(Box::new(g)), colors: Vec::new() }
    }
}

impl From<S3> for Match {
    fn from(g: S3) -> Match {
        Match { part: Part::S3(Box::new(g)), colors: Vec::new() }
    }
}

/// Settlers II counts "game frames" of 50 ms.
const S2_MS: u32 = 50;
/// Settlers III thinks every 25 ms; two of these steps are a tick here, which
/// halves the number of network messages.
const S3_STEPS: u32 = 2;
const S3_MS: u32 = S3_STEPS * wusel_s3::timer::SLICE;

impl Match {
    /// The Settlers IV part, if that game takes part.
    pub fn s4(&self) -> Option<&Game> {
        if let Part::S4(g) = &self.part { Some(g) } else { None }
    }

    pub fn s4_mut(&mut self) -> Option<&mut Game> {
        if let Part::S4(g) = &mut self.part { Some(g) } else { None }
    }

    pub fn into_s4(self) -> Option<Game> {
        if let Part::S4(g) = self.part { Some(*g) } else { None }
    }

    /// The Settlers II part.
    pub fn s2(&self) -> Option<&S2> {
        if let Part::S2(g) = &self.part { Some(g) } else { None }
    }

    /// To take its notes; everything else would be seen by this machine only.
    pub fn s2_mut(&mut self) -> Option<&mut S2> {
        if let Part::S2(g) = &mut self.part { Some(g) } else { None }
    }

    /// The Settlers III part.
    pub fn s3(&self) -> Option<&S3> {
        if let Part::S3(g) = &self.part { Some(g) } else { None }
    }

    /// To take its notices; everything else would be seen by this machine only.
    pub fn s3_mut(&mut self) -> Option<&mut S3> {
        if let Part::S3(g) = &mut self.part { Some(g) } else { None }
    }

    /// The games that take part.
    pub fn games(&self) -> Vec<GameId> {
        vec![match &self.part {
            Part::S4(_) => GameId::S4,
            Part::S2(_) => GameId::S2,
            Part::S3(_) => GameId::S3,
        }]
    }

    /// The colour of a player, a number of [`setup::COLORS`].
    pub fn color(&self, player: u8) -> u8 {
        let at = usize::from(player).saturating_sub(1);
        self.colors.get(at).copied().unwrap_or(at as u8) % setup::COLORS
    }

    /// In the order of the players.
    pub fn set_colors(&mut self, colors: Vec<u8>) {
        self.colors = colors;
    }

    /// Ticks since the match began.
    pub fn tick(&self) -> u32 {
        match &self.part {
            Part::S4(g) => g.tick,
            Part::S2(g) => g.now(),
            Part::S3(g) => g.now / S3_MS,
        }
    }

    /// Length of a tick in milliseconds at normal speed.
    pub fn tick_ms(&self) -> u32 {
        match &self.part {
            Part::S4(_) => MS_PER_TICK,
            Part::S2(_) => S2_MS,
            Part::S3(_) => S3_MS,
        }
    }

    /// Run one tick with everybody's orders (issuing player, order). What the
    /// rules forbid does nothing, on every machine alike; so do orders for
    /// another game.
    pub fn step(&mut self, orders: &[(u8, Order)]) {
        match &mut self.part {
            Part::S4(g) => {
                let own = |(p, o): &(u8, Order)| if let Order::S4(c) = o { Some((*p, c.clone())) } else { None };
                g.step(&orders.iter().filter_map(own).collect::<Vec<_>>());
            }
            Part::S2(g) => {
                for (p, o) in orders {
                    if let (Order::S2(c), Some(player)) = (o, p.checked_sub(1))
                        && let Err(why) = g.command(player, c)
                    {
                        log::debug!("player {p}: {c:?}: {why:?}");
                    }
                }
                g.step();
            }
            Part::S3(g) => {
                for (p, o) in orders {
                    if let (Order::S3(c), Some(player)) = (o, p.checked_sub(1))
                        && let Err(why) = g.apply(player, c)
                    {
                        log::debug!("player {p}: {c:?}: {why:?}");
                    }
                }
                for _ in 0..S3_STEPS {
                    g.step();
                }
            }
        }
    }

    /// Number of players (tribes, not people).
    pub fn players(&self) -> u8 {
        let n = match &self.part {
            Part::S4(g) => g.players.len(),
            Part::S2(g) => g.players.len(),
            Part::S3(g) => g.players.len(),
        };
        n as u8
    }

    /// The computer's level (1–3) if it plays for `player`, else 0.
    pub fn ai_level(&self, player: u8) -> u8 {
        match &self.part {
            Part::S4(g) => g.ai_level(player),
            Part::S2(_) | Part::S3(_) => 0,
        }
    }

    /// Let the computer play for `player` (level 1–3) or a person (0),
    /// before the match runs; afterwards it takes an order ([`Match::ai_order`]).
    pub fn set_ai(&mut self, player: u8, level: u8) {
        match &mut self.part {
            Part::S4(g) => g.set_ai(player, level),
            // their computer players are still to come
            Part::S2(_) | Part::S3(_) => {}
        }
    }

    /// The order that lets the computer play for `player` (level 1–3) or
    /// gives the seat back to a person (0).
    pub fn ai_order(&self, player: u8, level: u8) -> Option<Order> {
        match &self.part {
            Part::S4(_) => Some(Order::S4(S4Command::SetAi { player, level })),
            Part::S2(_) | Part::S3(_) => None,
        }
    }

    pub fn defeated(&self, player: u8) -> bool {
        let at = usize::from(player).wrapping_sub(1);
        match &self.part {
            Part::S4(g) => g.defeated(player),
            Part::S2(g) => g.players.get(at).is_some_and(|p| p.defeated),
            Part::S3(g) => g.players.get(at).is_some_and(|p| p.lost),
        }
    }

    /// Which player sits at this machine. Scripts ask for it; it is not part
    /// of the shared state and is lost with every state that is loaded.
    pub fn set_local_player(&mut self, player: u8) {
        if let Part::S4(g) = &mut self.part {
            g.script.local_player = player;
        }
    }

    /// Hash of the whole state: equal on every machine.
    pub fn state_hash(&self) -> u64 {
        match &self.part {
            Part::S4(g) => g.state_hash(),
            Part::S2(g) => g.hash(),
            Part::S3(g) => g.hash(),
        }
    }

    /// Hash of the tick and the random generator only: cheap enough for
    /// every second of a big match, and any difference reaches the generator
    /// soon.
    pub fn quick_hash(&self) -> u64 {
        let rng = match &self.part {
            Part::S4(g) => bincode::serialize(&g.rng),
            Part::S2(g) => bincode::serialize(&g.rng),
            Part::S3(g) => bincode::serialize(&g.quick_hash()),
        };
        fnv(0xcbf2_9ce4_8422_2325 ^ self.tick() as u64, &rng.unwrap_or_default())
    }

    /// Hashes of the state's parts by name, to tell where two machines began
    /// to differ.
    pub fn part_hashes(&self) -> Vec<(&'static str, u64)> {
        fn h<T: Serialize>(name: &'static str, v: &T) -> (&'static str, u64) {
            (name, fnv(0xcbf2_9ce4_8422_2325, &bincode::serialize(v).unwrap_or_default()))
        }
        match &self.part {
            Part::S4(g) => vec![
                h("rng", &g.rng),
                h("world", &g.world),
                h("entities", &g.entities),
                h("scheduler", &g.sched),
                h("players", &g.players),
                h("requests", &g.requests),
                h("script", &g.script),
                h("military", &g.mil),
            ],
            Part::S2(g) => vec![
                h("rng", &g.rng),
                h("world", &g.world),
                h("events", &g.events),
                h("players", &g.players),
                ("everything", g.hash()),
            ],
            Part::S3(g) => vec![
                h("movables", &g.movables),
                h("buildings", &g.buildings),
                h("objects", &g.objects),
                h("economy", &g.economy),
                h("players", &g.players),
                ("everything", g.hash()),
            ],
        }
    }

    /// The state for other machines and replays of this very version (for
    /// savegames see the client's `savegame`): the game's number, length and
    /// state, then the colours.
    pub fn to_bytes(&self) -> Vec<u8> {
        let (id, state) = match &self.part {
            Part::S4(g) => (GameId::S4, bincode::serialize(g).expect("serialize game")),
            Part::S2(g) => (GameId::S2, g.save().expect("serialize game")),
            Part::S3(g) => (GameId::S3, g.save()),
        };
        let mut out = vec![id as u8];
        out.extend_from_slice(&(state.len() as u64).to_le_bytes());
        out.extend_from_slice(&state);
        out.extend_from_slice(&self.colors);
        out
    }

    pub fn from_bytes(b: &[u8], book: &Rulebook) -> Result<Match, String> {
        let (&id, r) = b.split_first().ok_or("the state is empty")?;
        let (len, r) = r.split_first_chunk::<8>().ok_or("the state is cut short")?;
        let len = usize::try_from(u64::from_le_bytes(*len)).map_err(|e| e.to_string())?;
        let (state, colors) = r.split_at_checked(len).ok_or("the state is cut short")?;
        if colors.len() > wusel_game::MAX_PLAYERS {
            return Err("the state has too many colours".into());
        }
        let mut m: Match = match GameId::from_number(id) {
            Some(GameId::S4) => {
                let rules = book.s4.clone().ok_or("the files of Settlers IV are missing")?;
                let mut g: Game = bincode::deserialize(state).map_err(|e| format!("reading the state: {e}"))?;
                g.rebuild_derived(rules);
                g.into()
            }
            Some(GameId::S2) => S2::load(state).map_err(|e| e.to_string())?.into(),
            Some(GameId::S3) => S3::load(state).map_err(|e| e.to_string())?.into(),
            Some(game) => return Err(format!("this version cannot play {} yet", game.title())),
            None => return Err(format!("the match needs a game this version does not know ({id})")),
        };
        m.colors = colors.to_vec();
        Ok(m)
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
        let order = [(1, Order::from(S4Command::Wander { player: 1, on: true }))];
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
