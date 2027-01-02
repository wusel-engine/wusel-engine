//! What players show to their allies: look here, attack here, help here, and lines they draw on
//! the land.
//!
//! A signal travels as an [`Order`], so it is there in the same tick for
//! everybody, in replays and for spectators. No rule asks for it: it only lies
//! in the news of a match for a few seconds, which are neither saved nor part
//! of the hash. Who joins later does not see the old ones.

use crate::mixed::s3_ground;
use crate::{GameId, Match, NEWS_TICKS, Order, Part, add_news, later};
use serde::{Deserialize, Serialize};
use wusel_game::grid::Pos;
use wusel_s2::geometry::Pt;

/// What somebody wants to say with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Signal {
    Look,
    Attack,
    Help,
    // Released versions do not know the following ones, and would understand nothing any more of a
    // turn in which one of them comes. So they are never written: see [`Signal::orders`].
    /// Danger here.
    #[serde(skip)]
    Careful,
    /// We meet here.
    #[serde(skip)]
    Gather,
    /// I am on my way there.
    #[serde(skip)]
    Coming,
    /// Away from here.
    #[serde(skip)]
    Back,
}

/// [`Order::Answer`] to a script that no match has: nobody asks for it, and released versions
/// ignore it.
const NO_SCRIPT: u8 = u8::MAX;

impl Signal {
    pub const ALL: [Signal; 7] =
        [Signal::Look, Signal::Attack, Signal::Help, Signal::Careful, Signal::Gather, Signal::Coming, Signal::Back];

    /// The one that every version knows and shows in its place.
    pub fn plain(self) -> Signal {
        match self {
            Signal::Look | Signal::Attack | Signal::Help => self,
            Signal::Careful | Signal::Gather | Signal::Coming | Signal::Back => Signal::Look,
        }
    }

    /// What a player gives to show it, in this order and in one tick: of the newer ones first a
    /// note which one is meant, then the one that everybody knows.
    pub fn orders(self, at: [u16; 2]) -> Vec<Order> {
        let note = Order::Answer { script: NO_SCRIPT, question: place(at), choice: self as u8 };
        let plain = Order::Signal { signal: self.plain(), at };
        if self.plain() == self { vec![plain] } else { vec![note, plain] }
    }
}

fn place([x, y]: [u16; 2]) -> u32 {
    u32::from(x) | u32::from(y) << 16
}

/// Whether an order only belongs to a signal: nothing happens in the match by it.
pub fn is_of_signal(order: &Order) -> bool {
    matches!(order, Order::Signal { .. } | Order::Answer { script: NO_SCRIPT, .. })
}

/// What `player` means with a signal there, if a note among the orders before it says so.
fn meant(before: &[(u8, Order)], player: u8, signal: Signal, at: [u16; 2]) -> Signal {
    let noted = before.iter().rev().filter(|o| o.0 == player).find_map(|(_, order)| match order {
        Order::Answer { script: NO_SCRIPT, question, choice } if *question == place(at) => Signal::ALL.get(usize::from(*choice)).copied(),
        _ => None,
    });
    noted.filter(|n| *n != n.plain() && n.plain() == signal).unwrap_or(signal)
}

/// A signal of a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    pub player: u8,
    pub signal: Signal,
    /// As in [`Order::Signal`].
    pub at: [u16; 2],
    pub tick: u32,
}

/// So many of one player at most are taken within [`LATELY`]: more would only
/// disturb. Every machine counts for itself, whatever the others let through.
pub const MOST: usize = 10;
/// About ten seconds.
const LATELY: u32 = 2 * NEWS_TICKS;

/// A piece of a line of a player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    pub player: u8,
    /// As in [`Order::Signal`]. None: the player's lines go away.
    pub points: Vec<[u16; 2]>,
    /// From the last point of the player's last piece.
    pub goes_on: bool,
    pub tick: u32,
}

/// So many points a piece has at most, and so many pieces of one player are taken while the match
/// remembers them.
pub const POINTS: usize = 32;
const PIECES: usize = 25;

impl Match {
    /// The signals after a tick, as far as the match still remembers them.
    pub fn signals(&self, after: u32) -> impl Iterator<Item = &Shown> {
        // (they are kept longer, only to be counted)
        later(&self.signals, after.max(self.tick().saturating_sub(NEWS_TICKS)))
    }

    pub(crate) fn take_signals(&mut self, orders: &[(u8, Order)]) {
        let tick = self.tick();
        let mut new: Vec<Shown> = Vec::new();
        while self.signals.front().is_some_and(|(t, _)| t + LATELY <= tick) {
            self.signals.pop_front();
        }
        for (n, (player, order)) in orders.iter().enumerate() {
            let Order::Signal { signal, at } = order else { continue };
            // (they come from the network)
            if *player == 0 || !self.plays(*player) || !self.is_on_land(*at) {
                continue;
            }
            let before = self.signals.iter().map(|(_, s)| s);
            if before.chain(&new).filter(|s| s.player == *player).count() < MOST {
                let signal = meant(&orders[..n], *player, *signal, *at);
                new.push(Shown { player: *player, signal, at: *at, tick });
            }
        }
        self.signals.extend(new.into_iter().map(|s| (tick, s)));
    }

    /// The pieces of lines after a tick, as far as the match still remembers them.
    pub fn lines(&self, after: u32) -> impl Iterator<Item = &Drawn> {
        later(&self.lines, after)
    }

    pub(crate) fn take_lines(&mut self, orders: &[(u8, Order)]) {
        let tick = self.tick();
        let mut new: Vec<Drawn> = Vec::new();
        for (player, order) in orders {
            let Order::Draw { points, goes_on } = order else { continue };
            // (they come from the network)
            let wrong = *player == 0 || !self.plays(*player) || points.len() > POINTS;
            if wrong || !points.iter().all(|at| self.is_on_land(*at)) {
                continue;
            }
            let before = self.lines.iter().filter(|(t, _)| t + NEWS_TICKS > tick).map(|(_, d)| d);
            if before.chain(&new).filter(|d| d.player == *player).count() < PIECES {
                new.push(Drawn { player: *player, points: points.clone(), goes_on: *goes_on, tick });
            }
        }
        add_news(&mut self.lines, tick, new);
    }

    /// Whether `to` is told about the signals of `from`: a player and the allies.
    pub fn is_shown(&self, from: u8, to: u8) -> bool {
        from == to || self.are_allies(from, to)
    }

    /// Whether two players (counted from 1) are on the same side now.
    pub fn are_allies(&self, a: u8, b: u8) -> bool {
        if a == 0 || b == 0 || a.max(b) > self.players() || !self.plays(a) || !self.plays(b) {
            return false;
        }
        match &self.part {
            Part::S4(g) => !g.enemies(a, b),
            Part::S2(g) => g.is_ally(a - 1, b - 1),
            Part::S3(g) => g.read().is_some_and(|r| r.same_team(a - 1, b - 1)),
            Part::Wl(g) => {
                let team = |p: u8| g.players[usize::from(p)].team;
                a == b || team(a) != 0 && team(a) == team(b)
            }
            // (Settlers IV knows all of them)
            Part::Mixed(m) => !m.s4.enemies(a, b),
        }
    }

    fn is_on_land(&self, [x, y]: [u16; 2]) -> bool {
        let (w, h) = match &self.part {
            Part::S4(g) => (g.world.w, g.world.h),
            Part::Mixed(m) => (m.s4.world.w, m.s4.world.h),
            Part::S2(g) => (g.world.size().w.into(), g.world.size().h.into()),
            Part::S3(g) => g.size(),
            Part::Wl(g) => (g.ground.size.w.into(), g.ground.size.h.into()),
        };
        i32::from(x) < w && i32::from(y) < h
    }

    /// A place of the land as this player knows it, as an [`Order::Signal`]
    /// says it: in a match of several games they count differently.
    pub fn place_for_all(&self, player: u8, [x, y]: [u16; 2]) -> [u16; 2] {
        let Part::Mixed(m) = &self.part else { return [x, y] };
        match self.game_of(player) {
            GameId::S1 | GameId::S2 => {
                let node = Pt::new(x, y);
                // (that in the middle can lie beyond the edge)
                let cell = m.grid().cells(node).next().unwrap_or_else(|| m.grid().cell(node));
                numbers(cell)
            }
            GameId::S3 => numbers(s3_ground::to_s4(wusel_s3::geo::at(x.into(), y.into()))),
            _ => [x, y],
        }
    }

    /// The way back: a place that somebody showed, as this player knows it.
    pub fn place_for(&self, player: u8, [x, y]: [u16; 2]) -> [u16; 2] {
        let Part::Mixed(m) = &self.part else { return [x, y] };
        let cell = Pos::new(x.into(), y.into());
        match self.game_of(player) {
            GameId::S1 | GameId::S2 => {
                let node = m.grid().node(cell);
                [node.x, node.y]
            }
            GameId::S3 => {
                let (x, y) = s3_ground::to_s3(cell).xy();
                [x, y].map(|v| v.max(0) as u16)
            }
            _ => [x, y],
        }
    }
}

fn numbers(cell: Pos) -> [u16; 2] {
    [cell.x, cell.y].map(|v| v.clamp(0, u16::MAX.into()) as u16)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rulebook;
    use std::sync::Arc;
    use wusel_game::game::Game;
    use wusel_game::rules::Rules;

    fn duel() -> Option<(Match, Rulebook)> {
        let d = wusel_formats::install::find()?;
        let rules = Arc::new(Rules::load(&d, false).unwrap());
        let map = wusel_formats::map::MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
        Some((Game::from_map(&map, rules.clone()).unwrap().into(), rules.into()))
    }

    fn order(signal: Signal, at: [u16; 2]) -> (u8, Order) {
        (1, Order::Signal { signal, at })
    }

    /// Nobody's state is another one because of them, and they go away.
    #[test]
    fn no_rule_knows_of_them() {
        let Some((mut a, book)) = duel() else { return };
        let mut b = Match::from_bytes(&a.to_bytes(), &book).unwrap();
        a.step(&[order(Signal::Attack, [30, 40])]);
        b.step(&[]);
        assert_eq!(a.state_hash(), b.state_hash());
        assert_eq!(a.to_bytes(), b.to_bytes());
        let shown: Vec<Shown> = a.signals(0).copied().collect();
        assert_eq!(shown, [Shown { player: 1, signal: Signal::Attack, at: [30, 40], tick: 1 }]);
        assert_eq!(a.signals(1).count(), 0);
        for _ in 0..NEWS_TICKS {
            a.step(&[]);
            b.step(&[]);
        }
        assert_eq!((a.signals(0).count(), a.state_hash()), (0, b.state_hash()));
    }

    /// Released versions would lose the match over a kind of signal that they do not know: only the
    /// three old ones are ever written, and the others are told beside them.
    #[test]
    fn newer_ones_are_told_beside_an_old_one() {
        for s in Signal::ALL {
            for o in s.orders([30, 40]) {
                assert!(is_of_signal(&o) && serde_json::to_string(&o).is_ok(), "{o:?}");
                assert!(!matches!(o, Order::Signal { signal, .. } if signal as u8 > Signal::Help as u8), "{o:?}");
            }
        }
        let Some((mut a, book)) = duel() else { return };
        let mut b = Match::from_bytes(&a.to_bytes(), &book).unwrap();
        for (tick, s) in (1..).zip(Signal::ALL) {
            a.step(&s.orders([30, 40]).into_iter().map(|o| (1, o)).collect::<Vec<_>>());
            b.step(&[]);
            assert_eq!(a.signals(tick - 1).map(|s| (s.player, s.signal)).collect::<Vec<_>>(), [(1, s)]);
        }
        assert_eq!((a.state_hash(), a.to_bytes()), (b.state_hash(), b.to_bytes()));
        // somebody else's note, one for another place, one that means nothing, one without a signal
        let note = |player, at, choice| (player, Order::Answer { script: NO_SCRIPT, question: place(at), choice });
        let back = Signal::Back as u8;
        for wrong in [note(2, [1, 1], back), note(1, [2, 1], back), note(1, [1, 1], 200), note(1, [1, 1], Signal::Attack as u8)] {
            // (so that none is too many)
            (0..LATELY).for_each(|_| a.step(&[]));
            let before = a.tick();
            a.step(&[wrong.clone(), order(Signal::Look, [1, 1])]);
            assert_eq!(a.signals(before).map(|s| s.signal).collect::<Vec<_>>(), [Signal::Look], "{wrong:?}");
        }
        let before = a.tick();
        a.step(&[note(1, [1, 1], back)]);
        assert_eq!(a.signals(before).count(), 0);
    }

    /// Ten in ten seconds are enough, whatever a machine sends, and nothing beyond the land.
    #[test]
    fn not_too_many() {
        let Some((mut m, _)) = duel() else { return };
        m.step(&[order(Signal::Look, [u16::MAX, 3]), (0, Order::Signal { signal: Signal::Look, at: [3, 3] })]);
        assert_eq!(m.signals(0).count(), 0);
        let many: Vec<_> = (1..=30).map(|n| order(Signal::Look, [n, n])).collect();
        m.step(&many[..4]);
        m.step(&many[4..]);
        assert_eq!(m.signals(0).map(|s| s.at[0]).collect::<Vec<_>>(), (1..=10).collect::<Vec<_>>());
        for _ in 0..NEWS_TICKS {
            m.step(&[]);
        }
        // (they are no longer shown, but still count)
        m.step(&[order(Signal::Help, [5, 5])]);
        assert_eq!(m.signals(0).count(), 0);
        for _ in NEWS_TICKS..LATELY {
            m.step(&[]);
        }
        m.step(&[order(Signal::Help, [5, 5])]);
        assert_eq!(m.signals(0).count(), 1);
    }

    /// Lines are no part of the state either; what cannot be right is left out.
    #[test]
    fn lines_are_shown_and_forgotten() {
        let Some((mut a, book)) = duel() else { return };
        let mut b = Match::from_bytes(&a.to_bytes(), &book).unwrap();
        let line = |player, points: &[[u16; 2]]| (player, Order::Draw { points: points.to_vec(), goes_on: false });
        let good = [[30, 40], [33, 41]];
        a.step(&[line(1, &good), line(0, &good), line(1, &[[3, 3], [u16::MAX, 3]]), line(1, &vec![[3, 3]; POINTS + 1]), line(1, &[])]);
        b.step(&[]);
        assert_eq!((a.state_hash(), a.to_bytes()), (b.state_hash(), b.to_bytes()));
        let seen: Vec<_> = a.lines(0).map(|d| (d.player, d.points.len())).collect();
        assert_eq!(seen, [(1, 2), (1, 0)]);
        for _ in 0..2 * PIECES {
            a.step(&[line(1, &good)]);
        }
        assert_eq!(a.lines(0).count(), PIECES);
        for _ in 0..NEWS_TICKS {
            a.step(&[]);
        }
        assert_eq!(a.lines(0).count(), 0);
    }
}
