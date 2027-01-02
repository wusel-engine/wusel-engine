// SPDX-License-Identifier: GPL-3.0-or-later

//! What people have agreed on before the match, as far as every game has it: how long the peace
//! lasts, for the clock on the screen, and giving up. The rules are in the games' own crates.

use crate::{GameId, Match, Order, S2Command, S3Command, S4Command, WlOrder};
use wusel_game::game::{BEAT, Game};

/// "It is over" is worth a sign for so many milliseconds.
const OVER: u64 = 20_000;

/// What a clock has to say about the peace at the beginning of a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Peace {
    /// Seconds.
    Left(u32),
    /// Since a moment.
    Over,
    /// It is over, but war machines and saboteurs still wait for so many seconds.
    Arms(u32),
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
        let (agreed, now) = (&g.tweaks.agreed, BEAT.ms(g.clock()));
        let arms = || {
            let wait = Peace::at(agreed.peace.saturating_add(agreed.later.into()), now).filter(|_| agreed.peace != 0)?;
            wait.left().map(Peace::Arms)
        };
        Peace::at(agreed.peace, now).or_else(arms).filter(|_| g.mil.winner.is_none())
    }

    /// It ends soon, or has ended.
    pub fn warns(self) -> bool {
        matches!(self, Peace::Over | Peace::Left(..=60) | Peace::Arms(..=60))
    }

    /// Seconds until it is over.
    pub fn left(self) -> Option<u32> {
        if let Peace::Left(s) = self { Some(s) } else { None }
    }

    /// Its last seconds, which everybody counts along.
    pub fn counts(self) -> Option<u32> {
        self.left().filter(|s| *s <= 10)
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

    /// `viewer` may know the numbers of `other` now: the one question for every page, window and line that tells
    /// something about others. Players are counted from 1. `alone`: see [`Self::tells_all_numbers`].
    pub fn may_compare(&self, viewer: u8, other: u8, alone: bool) -> bool {
        viewer == other || self.tells_all_numbers(alone) || self.shows_statistics(viewer, other)
    }

    /// As it was agreed (option `statistics_of_others`).
    fn shows_statistics(&self, viewer: u8, other: u8) -> bool {
        if let Some(g) = self.s4() {
            return g.shows_statistics(viewer, other);
        }
        let (viewer, other) = (viewer.saturating_sub(1), other.saturating_sub(1));
        if let Some(r) = self.s3().and_then(|s| s.read()) {
            return r.shows_statistics(viewer, other);
        }
        self.s2().is_none_or(|s| s.shows_statistics(viewer, other))
    }

    /// A script says what happens in it, as in every mission: what the others have may be a surprise.
    pub fn is_scripted(&self) -> bool {
        let of_s4 = |g: &wusel_game::game::Game| {
            let s = &g.script.setup;
            s.campaign || s.script.as_deref().is_some_and(crate::repeat::does_something)
        };
        self.scripts().is_some() || self.s4().is_some_and(of_s4)
    }

    /// Nobody is told anything by the numbers of the others that they should not know, whatever was
    /// agreed: somebody plays `alone`, without a script, or with cheats.
    pub fn tells_all_numbers(&self, alone: bool) -> bool {
        self.cheats().used() || alone && !self.is_scripted()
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

impl Match {
    /// With these orders `player` gives up for good, whatever was agreed: everything that holds land
    /// falls, and whoever is left stands still. Nobody can do that for somebody else: whose it is
    /// says the issuer. None: they cannot, or no longer.
    pub fn falling(&self, player: u8) -> Vec<Order> {
        let Some(usual) = self.giving_up(player) else { return Vec::new() };
        match self.game_of(player) {
            GameId::S4 => vec![Order::S4(S4Command::Fall { player })],
            // (nobody there is without a house)
            GameId::S1 | GameId::S2 => vec![Order::S2(S2Command::DestroyAll), usual],
            GameId::S3 => vec![Order::S3(S3Command::Fall)],
            GameId::Wl => vec![usual],
        }
    }

    /// With these nothing of `player` is left. That goes also after they have lost, where something can
    /// still stand.
    pub fn vanishing(&self, player: u8) -> Vec<Order> {
        if !self.plays(player) || self.computer(player).is_some() {
            return Vec::new();
        }
        match self.game_of(player) {
            GameId::S4 => vec![Order::S4(S4Command::Vanish { player })],
            GameId::S3 => vec![Order::S3(S3Command::Vanish)],
            GameId::S1 | GameId::S2 | GameId::Wl => self.falling(player),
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
        assert_eq!([11, 10, 1].map(|s| Peace::Left(s).counts()), [None, Some(10), Some(1)]);
        assert_eq!([Peace::Over, Peace::Arms(5)].map(Peace::counts), [None, None]);
    }
}
