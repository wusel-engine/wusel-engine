// SPDX-License-Identifier: GPL-3.0-or-later

//! Alliances that players make and end during a match, if the options allow
//! it ([`Options::treaties`](crate::state::Options::treaties)). JSettlers has
//! only the teams from the beginning of the match.
//!
//! Allies do not attack each other, see what the other one sees, share magic
//! that is for friends, and win together. An alliance begins when both have
//! offered it, and ends as soon as one of them wants it to. It is between two
//! players: the allies of an ally can still be enemies.

use crate::arena::MovableId;
use crate::notify::Notice;
use crate::read::Reader;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// What a player has agreed with the others, one bit for each of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Treaties {
    /// Those with whom it is not as the teams say: a friend from another
    /// team, or an enemy from the own one.
    changed: u32,
    /// Who was offered an alliance and has not answered yet.
    offered: u32,
}

fn bit(player: u8) -> u32 {
    1u32.checked_shl(player.into()).unwrap_or(0)
}

impl Reader<'_> {
    /// Whether the two are allies now, or the same player.
    pub fn same_team(self, a: u8, b: u8) -> bool {
        let of = |p: u8| self.s.players.get(p as usize).map(|p| (p.team, p.treaties.changed));
        a == b || of(a).zip(of(b)).is_some_and(|(x, y)| (x.0 == y.0) != (x.1 & bit(b) != 0))
    }

    /// Whether `player` has offered `to` an alliance and waits for the answer.
    pub fn offers_alliance(self, player: u8, to: u8) -> bool {
        self.s.players.get(player as usize).is_some_and(|p| p.treaties.offered & bit(to) != 0)
    }
}

impl World<'_> {
    /// `on`: offers an alliance or accepts one. Otherwise ends it or takes the
    /// offer back. `false`: there is nothing to change.
    pub(crate) fn set_ally(&mut self, player: u8, other: u8, on: bool) -> bool {
        let is_there = self.s.players.get(other as usize).is_some_and(|p| p.playing && !p.lost);
        if !self.s.options.treaties || player == other || !is_there {
            return false;
        }
        let allied = self.same_team(player, other);
        let offered = self.offers_alliance(player, other);
        match (on, allied) {
            (true, false) if self.offers_alliance(other, player) => {
                self.turn_over(player, other);
                self.notify(Notice::AllianceMade { player: other, with: player });
                self.notify(Notice::AllianceMade { player, with: other });
            }
            (true, false) if !offered => {
                self.s.players[player as usize].treaties.offered |= bit(other);
                self.notify(Notice::AllianceOffered { player: other, by: player });
            }
            (false, true) => {
                self.turn_over(player, other);
                self.notify(Notice::AllianceEnded { player: other, by: player });
                // those who stood side by side see each other now
                let both: Vec<MovableId> =
                    self.s.movables.iter().filter(|m| m.player == player || m.player == other).map(|m| m.id).collect();
                both.into_iter().for_each(|id| self.seen(id, true));
            }
            (false, false) if offered => self.s.players[player as usize].treaties.offered &= !bit(other),
            _ => return false,
        }
        true
    }

    /// Friends become enemies, or the other way round.
    fn turn_over(&mut self, a: u8, b: u8) {
        for (one, other) in [(a, b), (b, a)] {
            let t = &mut self.s.players[one as usize].treaties;
            t.changed ^= bit(other);
            t.offered &= !bit(other);
        }
    }
}
