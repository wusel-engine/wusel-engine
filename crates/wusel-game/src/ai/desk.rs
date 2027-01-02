//! Where a computer player sits while it thinks. All of them think at the same time, on as many
//! threads as there are, and still every machine gets the same orders: each one looks at the match
//! as it is at the end of the tick, has random numbers of its own, and writes its orders on its
//! own paper. The papers are put together in the order of the players.

use super::PlayerAi;
use crate::game::{Command, Game};
use crate::rng::Rand16;
use std::ops::Deref;

/// The match to look at (everything of [`Game`] can be asked for, nothing changed), chance and
/// paper.
pub struct Desk<'a> {
    game: &'a Game,
    pub rng: Rand16,
    orders: Vec<(u8, Command)>,
}

impl Deref for Desk<'_> {
    type Target = Game;

    fn deref(&self) -> &Game {
        self.game
    }
}

impl<'a> Desk<'a> {
    fn new(game: &'a Game, rng: Rand16) -> Self {
        Desk { game, rng, orders: Vec::new() }
    }

    /// An order of the player, for the next tick.
    pub(crate) fn ai_cmd(&mut self, player: u8, cmd: Command) {
        self.orders.push((player, cmd));
    }

    /// What will be done in the next tick, as far as this player can know.
    pub(super) fn ordered(&self) -> impl Iterator<Item = &Command> {
        self.game.ai.queue.iter().chain(&self.orders).map(|o| &o.1)
    }
}

impl Game {
    /// For something outside of the thinking of a tick (somebody begins, a script gives an order):
    /// with the random numbers of the match.
    pub(super) fn ai_at_desk<R>(&mut self, act: impl FnOnce(&mut Desk) -> R) -> R {
        let mut desk = Desk::new(self, self.rng);
        let answer = act(&mut desk);
        let Desk { rng, orders, .. } = desk;
        self.rng = rng;
        self.ai.queue.extend(orders);
        answer
    }

    /// Random numbers for one player in one tick.
    fn ai_chance(&self, player: u8) -> Rand16 {
        let mut x = self.rng.state ^ self.tick.wrapping_mul(0x9e37_79b1) ^ u32::from(player).wrapping_mul(0x0101_0101);
        for m in [0x85eb_ca6b, 0xc2b2_ae35] {
            x = (x ^ (x >> 15)).wrapping_mul(m);
        }
        Rand16::new(x ^ (x >> 16))
    }

    /// Everybody of `thinkers` thinks about this tick. Their notes are not in `self.ai.players`
    /// meanwhile, neither their own nor those of the others.
    pub(super) fn ai_think(&mut self, mut thinkers: Vec<(u8, PlayerAi)>) {
        if thinkers.is_empty() {
            return;
        }
        // (nothing changes until the last one is done)
        self.ai.towers = Some(self.ai_all_towers());
        let game = &*self;
        let mut papers: Vec<_> = thinkers.iter_mut().map(|(player, notes)| (*player, notes, Vec::new())).collect();
        wusel_threads::pool::each(&mut papers, |_, (player, notes, orders)| {
            let mut desk = Desk::new(game, game.ai_chance(*player));
            notes.think(&mut desk, *player);
            *orders = desk.orders;
        });
        let orders: Vec<_> = papers.into_iter().flat_map(|p| p.2).collect();
        self.ai.towers = None;
        self.ai.queue.extend(orders);
        for (player, notes) in thinkers {
            self.ai.players[usize::from(player) - 1] = notes;
        }
    }
}

impl PlayerAi {
    fn think(&mut self, g: &mut Desk, player: u8) {
        let i = u32::from(player) - 1;
        if g.tick % 64 == i % 64 && self.blind() {
            g.ai_see(player, &mut self.seen);
        }
        if self.census.dirty || (g.tick + 2 * i) % 16 == 0 {
            g.ai_census(player, &mut self.census);
        }
        if let Some(mut m) = self.mil.take() {
            m.execute(g, player, self);
            self.mil = Some(m);
        }
        if let Some(mut e) = self.eco.take() {
            if self.flags & 1 == 0 && !self.only_fights() {
                e.execute(g, player, self);
            }
            self.eco = Some(e);
        }
        if let Some(mut d) = self.dark.take() {
            if self.flags & 1 == 0 {
                d.execute(g, player, self);
            }
            self.dark = Some(d);
        }
    }
}
