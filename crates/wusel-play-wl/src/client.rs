// SPDX-License-Identifier: GPL-3.0-or-later

//! What the windows show and the state of a match does not have: how things
//! went over time.

use wusel_wl::State;
use wusel_wl::state::Class;

/// What the general statistics can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    Land,
    Workers,
    Buildings,
    Wares,
    Kills,
    Military,
}

impl Count {
    pub const ALL: [Count; 6] = [Count::Land, Count::Workers, Count::Buildings, Count::Wares, Count::Kills, Count::Military];
}

/// A player's wares at one moment.
#[derive(Clone, Debug)]
struct Sample {
    time: u32,
    /// By ware: made and used since the beginning, and there.
    made: Vec<u32>,
    used: Vec<u32>,
    stock: Vec<u32>,
}

/// What of the wares a line shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Made,
    Used,
    /// More made than used.
    Balance,
    Stock,
}

/// Milliseconds between two looks, as in the original.
const PAUSE: u32 = 30_000;

#[derive(Clone, Debug, Default)]
pub struct Client {
    /// For each of [`Count::ALL`] and each player: minutes and the number.
    pub curves: Vec<Vec<Vec<(f32, f32)>>>,
    /// By player, from 1 on.
    samples: Vec<Vec<Sample>>,
}

impl Client {
    pub fn curve(&self, count: Count, player: u8) -> &[(f32, f32)] {
        let all = self.curves.get(count as usize);
        all.and_then(|c| c.get(usize::from(player).wrapping_sub(1))).map_or(&[], Vec::as_slice)
    }

    /// Another state: what was measured does not belong to it.
    pub fn reset(&mut self) {
        self.samples.clear();
    }

    /// Looks at the wares of everybody now and then.
    pub fn look(&mut self, state: &State) {
        self.samples.resize_with(state.players.len(), Vec::new);
        for (n, player) in state.players.iter().enumerate().skip(1).filter(|p| p.1.plays) {
            let all = &mut self.samples[n];
            if all.last().is_some_and(|s| s.time > state.time) {
                all.clear();
            }
            if all.last().is_some_and(|s| state.time < s.time + PAUSE) {
                continue;
            }
            let mut stock = vec![0; state.data.wares.len()];
            for (_, e) in state.economies(n as u8).filter(|e| e.1.class == Class::Wares) {
                stock.iter_mut().zip(&e.stock).for_each(|(a, b)| *a += b);
            }
            all.push(Sample { time: state.time, made: player.produced.clone(), used: player.consumed.clone(), stock });
        }
    }

    /// Of a player's ware during the last milliseconds: when (0 to 1) and how much; of what is
    /// made and used: in each of the steps.
    pub fn flow(&self, player: u8, ware: usize, flow: Flow, last: u32) -> Vec<(f32, f32)> {
        const STEPS: u32 = 40;
        let Some(all) = self.samples.get(usize::from(player)).filter(|a| a.len() > 1) else { return Vec::new() };
        let end = all[all.len() - 1].time;
        let begin = end.saturating_sub(last);
        let step = (last / STEPS).max(PAUSE);
        let at = |t: u32| &all[all.partition_point(|s| s.time <= t).saturating_sub(1)];
        let get = |list: &[u32]| list.get(ware).copied().unwrap_or(0) as f32;
        let mut out = Vec::new();
        let mut t = begin.max(all[0].time);
        while t + step <= end {
            let (a, b) = (at(t), at(t + step));
            let made = get(&b.made) - get(&a.made);
            let used = get(&b.used) - get(&a.used);
            let value = match flow {
                Flow::Made => made,
                Flow::Used => used,
                Flow::Balance => made - used,
                Flow::Stock => get(&b.stock),
            };
            out.push(((t + step - begin) as f32 / last.max(1) as f32, value));
            t += step;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flows() {
        let one = |n: u32| Sample { time: n * PAUSE, made: vec![n * 2], used: vec![n], stock: vec![n + 5] };
        let c = Client { curves: Vec::new(), samples: vec![Vec::new(), (0..=20).map(one).collect()] };
        let made = c.flow(1, 0, Flow::Made, 20 * PAUSE);
        assert_eq!(made.len(), 20);
        assert!(made.iter().all(|v| v.1 == 2.0));
        assert_eq!(made.last().unwrap().0, 1.0);
        assert!(c.flow(1, 0, Flow::Balance, 20 * PAUSE).iter().all(|v| v.1 == 1.0));
        assert_eq!(c.flow(1, 0, Flow::Stock, 20 * PAUSE).last().unwrap().1, 25.0);
        // the last ten minutes only
        assert_eq!(c.flow(1, 0, Flow::Made, 10 * PAUSE).len(), 10);
        assert!(c.flow(2, 0, Flow::Made, 10 * PAUSE).is_empty());
    }
}
