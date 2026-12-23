//! Tribes of Settlers II and Settlers IV on one map.
//!
//! Both games run side by side with their own rules, and each knows all players. Who plays by
//! the rules of the other game is a guest there (`wusel_s2::guests`, `wusel_game::guests`):
//! he owns land and military buildings, but nobody works for him. After every tick a
//! [`Link`] carries over what matters in the other game: land, military buildings and their
//! soldiers, trees and stones, who is out.
//!
//! The map is one of Settlers IV. [`Grid`] says which node lies on which cells, `ground` what
//! the land allows in Settlers II.

mod grid;
mod ground;
mod link;
#[cfg(test)]
mod tests;

pub use grid::{CELLS, Grid};
pub use link::{Link, Pair};

use crate::save_layout;
use serde::{Deserialize, Serialize};
use wusel_game::game::{Command as S4Command, Game, MS_PER_TICK};
use wusel_game::grid::Pos;
use wusel_s2::State as S2;
use wusel_s2::geometry::Pt;
use wusel_s2::ground::Land;
use wusel_s2::notes::Note;
use wusel_s2::settings::{Control, PlayerSetup, Settings};
use wusel_stats::Changes;

#[derive(Clone)]
pub struct Mixed {
    pub s2: S2,
    pub s4: Game,
    pub(crate) rest: Rest,
}

/// Everything besides the two games.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Rest {
    pub grid: Grid,
    pub link: Link,
    /// Milliseconds that Settlers IV is behind. Its ticks are longer.
    behind: u32,
    /// Orders for its next tick.
    orders: Vec<(u8, S4Command)>,
}

impl Mixed {
    /// Begins a match on the map that `s4` stands on. `players` says who plays Settlers II;
    /// the others are [`Control::Guest`] there. In `s4` it is the other way round. `changes`:
    /// to the numbers of Settlers II, those of Settlers IV have been made. `chosen`: the cells
    /// where people have chosen to begin; what stands there finds room close by.
    pub fn new(mut s4: Game, chosen: &[Option<Pos>], players: &[PlayerSetup], mut settings: Settings, changes: &Changes) -> Result<Self, String> {
        let grid = Grid::new(s4.world.w, s4.world.h);
        // Everybody starts where Settlers IV has put him.
        settings.random_start = false;
        let land = Land::S2(ground::of(&s4, &grid));
        // Some maps have towers for a place that nobody took.
        let mut players = players.to_vec();
        for (n, player) in (1..).zip(&mut players) {
            if player.control == Control::Nobody && s4.mil.towers.keys().any(|&t| s4.entities.get(t).is_some_and(|e| e.owner == n)) {
                player.control = Control::Guest;
            }
        }
        let mut s2 = S2::new(land, &players, settings).map_err(|e| e.to_string())?;
        s2.set_numbers(changes);
        let mut link = Link::new(&grid);
        link.all_nature(&grid, &mut s2, &mut s4);
        const CLOSE: u32 = 5;
        let place = |(i, p): (usize, &wusel_game::game::PlayerState)| {
            let node = grid.node(p.start);
            let fits = |p: &Pt| s2.castle_possible(*p);
            let near = || std::iter::once(node).chain(grid.size().rings(node, CLOSE).map(|r| r.0)).find(fits);
            Some(chosen.get(i).copied().flatten().and_then(|_| near()).unwrap_or(node))
        };
        let starts: Vec<Option<Pt>> = s4.players.iter().enumerate().map(place).collect();
        s2.start(&starts).map_err(|e| e.to_string())?;
        let mut mixed = Self { s2, s4, rest: Rest { grid, link, behind: 0, orders: Vec::new() } };
        mixed.link();
        Ok(mixed)
    }

    fn link(&mut self) -> Vec<Note> {
        self.rest.link.run(&self.rest.grid, &mut self.s2, &mut self.s4)
    }

    /// Runs a tick of 50 milliseconds. The orders for Settlers II have been given already.
    /// Answers with the news of Settlers II.
    pub(crate) fn step(&mut self, orders: impl IntoIterator<Item = (u8, S4Command)>) -> Vec<Note> {
        let guest = |game: &Game, player: u8| game.is_guest(player);
        let orders = orders.into_iter().filter(|(player, _)| !guest(&self.s4, *player));
        self.rest.orders.extend(orders);
        self.s2.step();
        self.rest.behind += crate::S2_MS;
        while self.rest.behind >= MS_PER_TICK {
            self.rest.behind -= MS_PER_TICK;
            let orders = std::mem::take(&mut self.rest.orders);
            self.s4.step(&orders);
        }
        self.link()
    }

    /// Does this player (counted from 1) play Settlers II?
    pub fn plays_s2(&self, player: u8) -> bool {
        let at = usize::from(player).wrapping_sub(1);
        self.s2.players.get(at).is_some_and(|p| p.is_used() && p.control != Control::Guest)
    }

    /// Milliseconds since the last tick of Settlers IV, for smooth movements.
    pub fn since_s4(&self) -> u32 {
        self.rest.behind
    }

    pub fn grid(&self) -> &Grid {
        &self.rest.grid
    }

    /// The military buildings, which stand in both games.
    pub fn pairs(&self) -> &[Pair] {
        &self.rest.link.pairs
    }

    /// For tests: what is not as it should be after a tick.
    pub fn check(&self) -> Vec<String> {
        let mut faults = self.s2.check();
        faults.extend(self.rest.link.check(&self.rest.grid, &self.s2, &self.s4));
        faults
    }

    pub(crate) fn hash(&self) -> u64 {
        let rest = bincode::serialize(&self.rest).unwrap_or_default();
        crate::fnv(self.s2.hash() ^ self.s4.state_hash().rotate_left(1), &rest)
    }

    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        let s2 = self.s2.save().expect("serialize game");
        let s4 = bincode::serialize(&self.s4).expect("serialize game");
        let rest = bincode::serialize(&self.rest).expect("serialize match");
        bincode::serialize(&(s2, (wusel_game::SAVE_FORMAT, s4), (save_layout::SAVE_FORMAT, rest))).expect("serialize match")
    }

    /// `ready` gives Settlers IV the rules back, which are not saved.
    pub(crate) fn from_bytes(bytes: &[u8], ready: impl FnOnce(&mut Game)) -> Result<Self, String> {
        let bad = |e: bincode::Error| format!("reading the state: {e}");
        let (s2, (s4_format, s4), (format, rest)): (Vec<u8>, (u32, Vec<u8>), (u32, Vec<u8>)) =
            bincode::deserialize(bytes).map_err(bad)?;
        let s2 = S2::load(&s2).map_err(|e| e.to_string())?;
        let (mut s4, from) = wusel_game::save_layout::HISTORY.read::<Game>(&s4, s4_format)?;
        if let Some(from) = from {
            wusel_game::save_layout::upgrade(&mut s4, from.format);
        }
        let (rest, _) = save_layout::MIXED.read::<Rest>(&rest, format)?;
        if rest.grid != Grid::new(s4.world.w, s4.world.h) || s2.world.size() != rest.grid.size() {
            return Err("the two maps do not fit together".into());
        }
        ready(&mut s4);
        Ok(Self { s2, s4, rest })
    }
}
