// SPDX-License-Identifier: GPL-3.0-or-later

//! What people have agreed on before the match, as far as every game has it: how long the peace
//! lasts, for the clock on the screen, and giving up. The rules are in the games' own crates.

use crate::{GameId, Match, Order, S2Command, S3Command, S4Command, WlOrder};
use wusel_game::game::{Game, MS_PER_TICK};

/// "It is over" is worth a sign for so many milliseconds.
const OVER: u64 = 20_000;

/// What a clock has to say about the peace at the beginning of a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Peace {
    /// Seconds.
    Left(u32),
    /// Since a moment.
    Over,
}

impl Peace {
    /// `now`: milliseconds since the match began. `None`: everybody is at war, or never will be.
    pub fn at(minutes: u16, now: u64) -> Option<Peace> {
        let end = u64::from(minutes) * 60_000;
        match end.saturating_sub(now) {
            _ if minutes == 0 || minutes == u16::MAX => None,
            0 => (now - end < OVER).then_some(Peace::Over),
            left => Some(Peace::Left(left.div_ceil(1000) as u32)),
        }
    }

    pub fn of_s4(g: &Game) -> Option<Peace> {
        let now = u64::from(g.clock()) * u64::from(MS_PER_TICK);
        Peace::at(g.tweaks.agreed.peace, now).filter(|_| g.mil.winner.is_none())
    }

    /// It ends soon, or has ended.
    pub fn warns(self) -> bool {
        matches!(self, Peace::Over | Peace::Left(..=60))
    }
}

impl Match {
    pub fn peace(&self) -> Option<Peace> {
        if let Some(g) = self.s4() {
            return Peace::of_s4(g);
        }
        if let Some(s) = self.s3() {
            let ended = s.players.iter().any(|p| p.won);
            return Peace::at(s.options.agreed.peace, s.now.into()).filter(|_| !ended);
        }
        let s = self.s2()?;
        Peace::at(s.settings.options.peace, u64::from(s.now()) * u64::from(wusel_s2::data::FRAME_MS)).filter(|_| !s.decided)
    }

    /// `viewer` may look at the numbers of `other` now (option `statistics_of_others`). Players
    /// are counted from 1.
    pub fn shows_statistics(&self, viewer: u8, other: u8) -> bool {
        if let Some(g) = self.s4() {
            return g.shows_statistics(viewer, other);
        }
        let (viewer, other) = (viewer.saturating_sub(1), other.saturating_sub(1));
        if let Some(r) = self.s3().and_then(|s| s.read()) {
            return r.shows_statistics(viewer, other);
        }
        self.s2().is_none_or(|s| s.shows_statistics(viewer, other))
    }

    /// Whoever has lost only looks on. The rules of the other games say so themselves; in Widelands
    /// a script may end the match for somebody who still has houses. (Its story goes on.)
    pub fn is_too_late(&self, player: u8, order: &Order) -> bool {
        let Order::Wl(order) = order else { return false };
        !matches!(order, WlOrder::Screen(_) | WlOrder::Read(_)) && self.plays(player) && self.defeated(player)
    }

    /// With this order `player` gives up. `None`: they cannot, or no longer.
    pub fn giving_up(&self, player: u8) -> Option<Order> {
        self.computer(player).is_none().then(|| self.losing(player)).flatten()
    }

    /// The same also for a computer player: the cheat.
    pub fn losing(&self, player: u8) -> Option<Order> {
        if !self.plays(player) || self.defeated(player) || self.won(player) {
            return None;
        }
        if self.s4().is_some_and(|g| g.mil.winner.is_some()) || self.s3().is_some_and(|s| s.players.iter().any(|p| p.won)) {
            return None;
        }
        match self.game_of(player) {
            GameId::S4 => Some(Order::S4(S4Command::GiveUp { player })),
            GameId::S1 | GameId::S2 => Some(Order::S2(S2Command::Surrender)),
            GameId::S3 => Some(Order::S3(S3Command::GiveUp)),
            GameId::Wl => Some(Order::Wl(WlOrder::GiveUp)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_runs_out() {
        assert_eq!(Peace::at(0, 5), None);
        assert_eq!(Peace::at(u16::MAX, 5), None);
        assert_eq!(Peace::at(10, 0), Some(Peace::Left(600)));
        assert_eq!(Peace::at(10, 599_950), Some(Peace::Left(1)));
        assert_eq!(Peace::at(10, 600_000), Some(Peace::Over));
        assert_eq!(Peace::at(10, 620_000), None);
        assert!(!Peace::Left(61).warns() && Peace::Left(60).warns() && Peace::Over.warns());
    }
}
