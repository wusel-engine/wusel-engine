// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody waits for who lets a match run by itself: a fight, a new house, a ware that runs
//! out, the end of a player. Nothing of it belongs to the match, it is only looked at.

use crate::{GameId, Match, S2, S3, Wl};
use std::collections::BTreeMap;
use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_stats::Subject;

/// Fewer than so many of a ware are gone all the time.
const FEW: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Somebody has beaten somebody else's soldier, whoever they are.
    Fight,
    /// A house of the player is finished.
    Finished,
    /// Nothing is left of a ware of which the player had some.
    Empty,
    /// A player is out.
    Beaten,
}

impl Event {
    pub const ALL: [Event; 4] = [Event::Fight, Event::Finished, Event::Empty, Event::Beaten];
}

/// It has happened: of what kind the house or ware is, as [`Match::word_of`] calls it, or whose
/// match is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Happened {
    Fight,
    Finished(String),
    Empty(String),
    Beaten(u8),
}

/// By the number of the kind, as in [`crate::sandbox::Change`].
type Counts = BTreeMap<u16, u32>;

/// How it was when somebody began to wait.
#[derive(Debug, Clone)]
pub struct Wait {
    event: Event,
    player: u8,
    fallen: u32,
    houses: Counts,
    /// The most there were of each since then.
    goods: Counts,
    out: Vec<bool>,
}

impl Wait {
    pub fn new(m: &Match, player: u8, event: Event) -> Wait {
        let houses = if event == Event::Finished { m.finished_houses(player) } else { Counts::new() };
        let goods = if event == Event::Empty { m.goods(player) } else { Counts::new() };
        Wait { event, player, fallen: m.fallen(), houses, goods, out: m.out() }
    }

    /// Whether it has happened by now. Not to be asked after every tick: all houses or wares are
    /// counted.
    pub fn look(&mut self, m: &Match) -> Option<Happened> {
        let word = |subject, kind| m.word_of(self.player, subject, kind).unwrap_or_default();
        match self.event {
            Event::Fight => (m.fallen() > self.fallen).then_some(Happened::Fight),
            Event::Finished => {
                let now = m.finished_houses(self.player);
                let more = now.iter().find(|(kind, n)| self.houses.get(kind).is_none_or(|before| *n > before));
                let done = more.map(|(kind, _)| Happened::Finished(word(Subject::Building, *kind)));
                self.houses = now;
                done
            }
            Event::Empty => {
                let now = m.goods(self.player);
                let gone = |kind: &u16| now.get(kind).is_none_or(|n| *n == 0);
                let empty = self.goods.iter().find(|(kind, n)| **n >= FEW && gone(kind)).map(|(kind, _)| *kind);
                for (kind, n) in now {
                    let most = self.goods.entry(kind).or_default();
                    *most = n.max(*most);
                }
                empty.map(|kind| Happened::Empty(word(Subject::Good, kind)))
            }
            Event::Beaten => {
                let new = m.out().iter().zip(&self.out).position(|(now, before)| *now && !before);
                new.map(|at| Happened::Beaten(at as u8 + 1))
            }
        }
    }
}

impl Match {
    fn out(&self) -> Vec<bool> {
        (1..=self.players()).map(|p| self.defeated(p)).collect()
    }

    /// Soldiers that somebody has beaten so far, in all games of the match.
    fn fallen(&self) -> u32 {
        let s4: u32 = self.s4().map_or(0, |g| g.mil.players.iter().map(|p| p.kills).sum());
        let beaten = |p: &wusel_s2::player::Player| p.statistics.current[wusel_s2::statistics::Stat::Vanquished].max(0) as u32;
        let s2: u32 = self.s2().map_or(0, |g| g.players.iter().map(beaten).sum());
        let s3: u32 = self.s3().map_or(0, |g| g.players.iter().map(|p| p.statistics.kills).sum());
        let wl: u32 = self.wl().map_or(0, |g| g.players.iter().map(|p| p.counts.killed).sum());
        s4 + s2 + s3 + wl
    }

    /// The finished houses of a player.
    pub fn finished_houses(&self, player: u8) -> Counts {
        let me = player.wrapping_sub(1);
        match self.game_of(player) {
            GameId::S4 => self.s4().map(|g| houses_s4(g, player)),
            GameId::S1 | GameId::S2 => self.s2().map(|g| houses_s2(g, me)),
            GameId::S3 => self.s3().map(|g| houses_s3(g, me)),
            GameId::Wl => self.wl().map(|g| houses_wl(g, player)),
        }
        .unwrap_or_default()
    }

    /// The wares a player has, those left out that somebody carries.
    pub fn goods(&self, player: u8) -> Counts {
        let me = player.wrapping_sub(1);
        let some = |all: Counts| all.into_iter().filter(|(_, n)| *n > 0).collect();
        match self.game_of(player) {
            GameId::S4 => self.s4().map(|g| (0u16..).zip(g.stock(player)).collect()),
            GameId::S1 | GameId::S2 => self.s2().map(|g| goods_s2(g, me)),
            GameId::S3 => self.s3().map(|g| goods_s3(g, me)),
            GameId::Wl => self.wl().map(|g| goods_wl(g, player)),
        }
        .map(some)
        .unwrap_or_default()
    }
}

fn count(kinds: impl Iterator<Item = u16>) -> Counts {
    let mut all = Counts::new();
    kinds.for_each(|k| *all.entry(k).or_default() += 1);
    all
}

fn houses_s4(g: &Game, player: u8) -> Counts {
    count(g.entities.of(player).filter(|e| e.alive).filter_map(|e| match &e.kind {
        // (ports and shipyards have a kind for every direction to the sea)
        Kind::Building(b) if b.site.is_none() => Some(wusel_game::ids::building::canonical(b.btype)),
        _ => None,
    }))
}

fn houses_s2(g: &S2, player: u8) -> Counts {
    use wusel_s2::object::Kind;
    count(g.objects().filter_map(|(_, o)| match &o.kind {
        Kind::Building(b) if b.node.player == player => Some(b.typ as u16),
        _ => None,
    }))
}

fn houses_s3(g: &S3, player: u8) -> Counts {
    count(g.buildings.iter().filter(|b| b.player == player && b.is_finished()).map(|b| b.kind.index() as u16))
}

fn houses_wl(g: &Wl, player: u8) -> Counts {
    let own = g.things().filter(|(_, t)| t.owner == player).filter_map(|(id, _)| g.as_building(id));
    count(own.filter(|b| b.construction().is_none()).map(|b| b.kind.index() as u16))
}

fn goods_s2(g: &S2, player: u8) -> Counts {
    use wusel_s2::data::Good;
    let Some(p) = g.players.get(usize::from(player)) else { return Counts::new() };
    let own = (0u16..).zip(Good::ALL).filter(|(_, good)| good.counted() == *good);
    own.map(|(n, good)| (n, p.stock.goods[good])).collect()
}

fn goods_s3(g: &S3, player: u8) -> Counts {
    let Some(r) = g.read() else { return Counts::new() };
    let mut all = Counts::new();
    for (_, o) in g.economy.offers.iter().filter(|(_, o)| r.owner(o.at) == Some(player)) {
        *all.entry(o.good.index() as u16).or_default() += u32::from(o.amount);
    }
    all
}

fn goods_wl(g: &Wl, player: u8) -> Counts {
    use wusel_formats_wl::model::Item;
    let mut all = Counts::new();
    for (id, _) in g.things().filter(|(_, t)| t.owner == player) {
        let Some(store) = g.as_building(id).and_then(|b| b.warehouse()) else { continue };
        for w in g.tribe(player).wares.iter().flatten() {
            *all.entry(w.ware.index() as u16).or_default() += store.stock(Item::Ware(w.ware));
        }
    }
    all
}
