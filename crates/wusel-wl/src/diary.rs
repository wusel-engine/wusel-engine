// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! How everybody was doing in the course of a match, for the statistics. No
//! rule asks for it, so it is no part of the state: whoever steps the match
//! keeps it.

use crate::building::Use;
use crate::state::{Class, State, What};
use serde::{Deserialize, Serialize};

/// What the general statistics show, in the order of their buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    Land,
    Workers,
    Buildings,
    Wares,
    Productivity,
    Ships,
    WarshipsLost,
    WarshipsBeaten,
    Casualties,
    Kills,
    SitesLost,
    SitesBeaten,
    HousesLost,
    HousesBeaten,
    Military,
    /// What the win condition counts.
    Points,
}

impl Count {
    pub const ALL: [Count; 16] = [
        Count::Land,
        Count::Workers,
        Count::Buildings,
        Count::Wares,
        Count::Productivity,
        Count::Ships,
        Count::WarshipsLost,
        Count::WarshipsBeaten,
        Count::Casualties,
        Count::Kills,
        Count::SitesLost,
        Count::SitesBeaten,
        Count::HousesLost,
        Count::HousesBeaten,
        Count::Military,
        Count::Points,
    ];
}

/// By [`Count`].
pub type Counts = [u32; Count::ALL.len()];

/// A ware of a player: its number, made and used since the look before, and how many there are.
pub type Flow = (u16, u32, u32, u32);

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    pub time: u32,
    /// By player, the first one is nobody.
    pub counts: Vec<Counts>,
    /// Those with anything to tell, by player and number.
    pub wares: Vec<Vec<Flow>>,
}

/// Milliseconds between two looks.
pub const PAUSE: u32 = 30_000;
/// The most that are kept. When there are more, every two become one.
const MOST: usize = 960;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diary {
    /// How often the pause has doubled.
    doubled: u8,
    looks: Vec<Look>,
    /// Made and used until the last look, by player and ware.
    until: Vec<Vec<(u32, u32)>>,
}

impl Diary {
    pub fn pause(&self) -> u32 {
        PAUSE << self.doubled
    }

    pub fn looks(&self) -> &[Look] {
        &self.looks
    }

    pub fn wants(&self, time: u32) -> bool {
        self.looks.last().is_none_or(|l| time >= l.time + self.pause())
    }

    pub fn look(&mut self, state: &State) {
        let kinds = state.data.wares.len();
        self.until.resize_with(state.players.len(), || vec![(0, 0); kinds]);
        let mut wares = vec![Vec::new(); state.players.len()];
        for (n, p) in state.players.iter().enumerate().skip(1).filter(|p| p.1.plays) {
            let mut stock = vec![0; kinds];
            for (_, e) in state.economies(n as u8).filter(|e| e.1.class == Class::Wares) {
                stock.iter_mut().zip(&e.stock).for_each(|(a, b)| *a += b);
            }
            for (w, there) in stock.into_iter().enumerate() {
                let now = (p.produced.get(w).copied().unwrap_or(0), p.consumed.get(w).copied().unwrap_or(0));
                let old = std::mem::replace(&mut self.until[n][w], now);
                let one = (w as u16, now.0.saturating_sub(old.0), now.1.saturating_sub(old.1), there);
                if one.1 + one.2 + one.3 > 0 {
                    wares[n].push(one);
                }
            }
        }
        self.add(Look { time: state.time, counts: state.counts(), wares });
    }

    /// The next one.
    pub fn add(&mut self, look: Look) {
        self.looks.push(look);
        if self.looks.len() <= MOST {
            return;
        }
        self.doubled += 1;
        let old = std::mem::take(&mut self.looks);
        let mut left: Option<Look> = None;
        for l in old {
            match left.take() {
                None => left = Some(l),
                Some(first) => self.looks.push(both(first, l)),
            }
        }
        // (the odd one is the newest, it waits for no other)
        self.looks.extend(left);
    }
}

/// The later one, with what was made and used since the look before the first.
fn both(first: Look, mut second: Look) -> Look {
    for (a, b) in first.wares.into_iter().zip(&mut second.wares) {
        for (w, made, used, _) in a {
            match b.binary_search_by_key(&w, |f| f.0) {
                Ok(i) => {
                    b[i].1 += made;
                    b[i].2 += used;
                }
                Err(i) if made + used > 0 => b.insert(i, (w, made, used, 0)),
                Err(_) => {}
            }
        }
    }
    second
}

impl State {
    /// How everybody is doing now, by player.
    pub fn counts(&self) -> Vec<Counts> {
        let mut all = vec![Counts::default(); self.players.len()];
        let mut sites = vec![(0, 0); self.players.len()];
        let mut strength = vec![0u64; self.players.len()];
        for p in self.ground.size.points() {
            all[usize::from(self.ground[p].owner)][Count::Land as usize] += 1;
        }
        for (id, t) in self.things() {
            let n = usize::from(t.owner);
            match &t.what {
                What::Building(b) => {
                    all[n][Count::Buildings as usize] += 1;
                    if let Use::Production(p) | Use::Training(p, _) = &b.part {
                        sites[n].0 += 1;
                        sites[n].1 += p.productivity();
                    }
                    // (who has learned nothing yet is only a number in a warehouse)
                    if let Use::Warehouse(w) = &b.part {
                        let soldiers = w.stocks(Class::Workers).into_iter().filter(|s| self.data.workers[s.0].soldier.is_some()).map(|s| s.1).sum::<u32>();
                        strength[n] += 1000 * u64::from(soldiers.saturating_sub(w.soldiers.len() as u32));
                    }
                }
                What::Bob(_) => {
                    if let Some(s) = self.as_soldier(id) {
                        let level: u64 = s.levels.iter().map(|l| u64::from(*l)).sum();
                        let most = u64::from(self.as_worker(id).map_or(1, |w| self.max_total_level(w.kind)).max(1));
                        // a hero is worth twenty beginners
                        strength[n] += 1000 * level * level * 19 / (most * most) + 1000;
                    }
                }
                _ => {}
            }
        }
        for (_, e) in self.economies.iter() {
            let n = usize::from(e.player);
            match e.class {
                Class::Wares => all[n][Count::Wares as usize] += e.stock.iter().sum::<u32>(),
                Class::Workers => {
                    let counts = |w: usize| {
                        let d = &self.data.workers[w];
                        d.soldier.is_none() && !d.buildcost.as_ref().is_some_and(|c| c.is_empty())
                    };
                    all[n][Count::Workers as usize] += e.stock.iter().enumerate().filter(|s| counts(s.0)).map(|s| s.1).sum::<u32>();
                }
            }
        }
        let points = self.script.as_ref().map_or(&[][..], |s| &s.counted);
        for (n, p) in self.players.iter().enumerate() {
            let c = &mut all[n];
            if !p.plays {
                *c = Counts::default();
                continue;
            }
            c[Count::Productivity as usize] = sites[n].1 / sites[n].0.max(1);
            c[Count::Military as usize] = ((strength[n] + 500) / 1000) as u32;
            c[Count::Casualties as usize] = p.counts.lost;
            c[Count::Kills as usize] = p.counts.killed;
            c[Count::SitesLost as usize..=Count::HousesBeaten as usize].copy_from_slice(&p.counts.houses);
            c[Count::Points as usize] = points.get(n).copied().unwrap_or(0);
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_matches_keep_few_looks_and_forget_no_ware() {
        let mut d = Diary::default();
        let mut made = 0;
        for n in 0..5000u32 {
            let time = n * PAUSE;
            if d.wants(time) {
                let since = time - d.looks.last().map_or(0, |l| l.time);
                made += since;
                d.add(Look { time, counts: Vec::new(), wares: vec![Vec::new(), vec![(3, since, 1, n)]] });
            }
        }
        assert!(d.looks.len() <= MOST && d.looks.len() > MOST / 2);
        assert!(d.looks.windows(2).all(|w| w[1].time > w[0].time));
        assert_eq!(d.looks.iter().map(|l| l.wares[1][0].1).sum::<u32>(), made);
    }
}
