// SPDX-License-Identifier: GPL-3.0-or-later

//! What the windows show and the state of a match does not have: how things
//! went over time.

use crate::asked::Asked;
use std::sync::Arc;
pub use wusel_wl::diary::Count;
use wusel_wl::diary::Diary;

/// What of the wares a line shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Made,
    Used,
    /// More made than used.
    Balance,
    Stock,
}

#[derive(Clone, Debug, Default)]
pub struct Client {
    /// Kept with the match, so that it goes on after loading.
    pub diary: Arc<Diary>,
    /// The lines about the goal of the match, by player; first those for somebody who only
    /// watches.
    pub goal: Vec<Vec<String>>,
    /// What each player is asked, in the same order.
    pub asked: Vec<Option<Asked>>,
    /// The pictures a second and so on, beside the time.
    pub numbers: Vec<String>,
}

impl Client {
    /// Minutes and the number.
    pub fn curve(&self, count: Count, player: u8) -> Vec<(f32, f32)> {
        let one = |l: &wusel_wl::diary::Look| Some((l.time as f32 / 60_000.0, l.counts.get(usize::from(player))?[count as usize] as f32));
        self.diary.looks().iter().filter_map(one).collect()
    }

    /// Another state: what was measured does not belong to it.
    pub fn reset(&mut self) {
        *self = Client::default();
    }

    pub fn goal(&self, player: Option<u8>) -> &[String] {
        self.goal.get(usize::from(player.unwrap_or(0))).map_or(&[], |l| l)
    }

    pub fn asked(&self, player: u8) -> Option<&Asked> {
        self.asked.get(usize::from(player))?.as_ref()
    }

    /// Of a player's ware during the last milliseconds: when (0 to 1) and how much; of what is
    /// made and used: in each of the steps.
    pub fn flow(&self, player: u8, ware: usize, flow: Flow, last: u32) -> Vec<(f32, f32)> {
        const STEPS: u32 = 40;
        let all = self.diary.looks();
        let [first, .., newest] = all else { return Vec::new() };
        let end = newest.time;
        let begin = end.saturating_sub(last);
        let step = (last / STEPS).max(self.diary.pause());
        let of = |l: &wusel_wl::diary::Look| {
            let own = l.wares.get(usize::from(player));
            own.and_then(|w| w.binary_search_by_key(&ware, |f| usize::from(f.0)).ok().map(|i| w[i])).unwrap_or_default()
        };
        let place = |t: u32| all.partition_point(|l| l.time <= t);
        let mut out = Vec::new();
        let mut t = begin.max(first.time);
        while t + step <= end {
            let some = &all[place(t)..place(t + step)];
            let (made, used) = some.iter().map(of).fold((0, 0), |a, f| (a.0 + f.1, a.1 + f.2));
            let value = match flow {
                Flow::Made => made as f32,
                Flow::Used => used as f32,
                Flow::Balance => made as f32 - used as f32,
                Flow::Stock => of(&all[place(t + step) - 1]).3 as f32,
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
    use wusel_wl::diary::{Look, PAUSE};

    #[test]
    fn flows() {
        let mut diary = Diary::default();
        for n in 0..=20u32 {
            let now = if n == 0 { (0, 0) } else { (2, 1) };
            diary.add(Look { time: n * PAUSE, counts: vec![Default::default(), [n; 16]], wares: vec![Vec::new(), vec![(0, now.0, now.1, n + 5)]] });
        }
        let c = Client { diary: Arc::new(diary), ..Client::default() };
        let made = c.flow(1, 0, Flow::Made, 20 * PAUSE);
        assert_eq!(made.len(), 20);
        assert!(made.iter().all(|v| v.1 == 2.0));
        assert_eq!(made.last().unwrap().0, 1.0);
        assert!(c.flow(1, 0, Flow::Balance, 20 * PAUSE).iter().all(|v| v.1 == 1.0));
        assert_eq!(c.flow(1, 0, Flow::Stock, 20 * PAUSE).last().unwrap().1, 25.0);
        // the last ten minutes only
        assert_eq!(c.flow(1, 0, Flow::Made, 10 * PAUSE).len(), 10);
        assert!(c.flow(1, 7, Flow::Made, 10 * PAUSE).iter().all(|v| v.1 == 0.0));
        assert_eq!(c.curve(Count::Points, 1).last(), Some(&(10.0, 20.0)));
        assert!(c.curve(Count::Points, 2).is_empty());
    }
}
