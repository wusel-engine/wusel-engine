//! Statistics history and chart: three rings of 16 samples (15 minutes,
//! one hour, four hours), sampled at tick 1 and every 840 ticks; the
//! statistics pages (containers 28, 75, 76) draw them into a 300×180
//! owner-drawn control. The history belongs to the screen, no rule asks for it; a savegame
//! has it beside the match ([`crate::savegame::Desk::curves`]). Where it is missing (an old
//! savegame, a network match) the match's own chronicle knows a part of it.

use super::Ui;
use super::panels::Stats;
use crate::sprite::{Batch, SpriteRef};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wusel_game::game::Game;
use wusel_match::{Match, chronicle::Number};

/// Ticks per game minute.
pub const MINUTE: u32 = 840;
/// Samples per ring.
pub const SLOTS: usize = 16;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerSample {
    /// Open land owned, in percent of all land.
    pub land: u32,
    pub civilians: u32,
    pub material: u32,
    pub soldiers: u32,
    pub kills: u32,
    pub losses: u32,
    pub buildings_lost: u32,
    pub goods: Vec<u32>,
    /// Of the local player: what was planned for nothing, and all that was ever made.
    pub free: Vec<u32>,
    pub made: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ring {
    /// Slot written last (−1 = none yet).
    pub head: i32,
    sub: u32,
    div: u32,
    /// Per slot: per player index.
    pub slots: Vec<Vec<PlayerSample>>,
}

impl Ring {
    fn new(div: u32) -> Self {
        Ring {
            head: -1,
            sub: 0,
            div,
            slots: vec![Vec::new(); SLOTS],
        }
    }

    /// Sample at chart position k (15 = newest … 0 = oldest).
    pub fn at(&self, k: usize) -> Option<&Vec<PlayerSample>> {
        if self.head < 0 {
            return None;
        }
        let i = (self.head as usize + SLOTS * 2 - (15 - k.min(15))) % SLOTS;
        Some(&self.slots[i])
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct History {
    pub rings: [Ring; 3],
    last_tick: Option<u32>,
    /// All samples by their tick, for whoever goes back in the match.
    #[serde(skip)]
    all: BTreeMap<u32, Vec<PlayerSample>>,
    /// The tick of the savegame the match goes on from, and what was known then.
    #[serde(skip)]
    start: Option<(u32, [Ring; 3])>,
}

impl Default for History {
    fn default() -> Self {
        History {
            rings: [Ring::new(0), Ring::new(3), Ring::new(15)],
            last_tick: None,
            all: BTreeMap::new(),
            start: None,
        }
    }
}

impl History {
    /// For a savegame; nothing if there is none yet.
    pub fn to_bytes(&self) -> Vec<u8> {
        match self.rings[0].head {
            -1 => Vec::new(),
            _ => wusel_net::msg::compress(&bincode::serialize(self).unwrap_or_default()),
        }
    }

    /// That of a savegame made at this tick or just before.
    fn from_bytes(bytes: &[u8], tick: u32) -> Option<Self> {
        let all: Self = bincode::deserialize(&wusel_net::msg::decompress(bytes)?).ok()?;
        let whole = |r: &Ring| r.slots.len() == SLOTS && (-1..SLOTS as i32).contains(&r.head);
        let fits = all.last_tick.is_some_and(|t| t <= tick && tick - t < MINUTE);
        (fits && all.rings.iter().all(whole)).then_some(all)
    }

    /// A minute is over.
    fn push(&mut self, now: &[PlayerSample]) {
        for r in &mut self.rings {
            r.sub += 1;
            if r.sub >= r.div || r.head == -1 {
                r.sub = 0;
                r.head = (r.head + 1) % SLOTS as i32;
            }
            r.slots[r.head as usize] = now.to_vec();
        }
    }

    /// The match is at this tick now. `false`: nothing is known of so long ago.
    fn go(&mut self, tick: u32) -> bool {
        let (from, rings) = match &self.start {
            Some(start) if start.0 > tick => return false,
            Some(start) => (start.0 + 1, start.1.clone()),
            None => (0, Self::default().rings),
        };
        let mut then = History { rings, last_tick: Some(tick), ..History::default() };
        self.all.range(from..=tick).for_each(|(_, s)| then.push(s));
        (self.rings, self.last_tick) = (then.rings, then.last_tick);
        true
    }

    /// What the match itself remembers: land, settlers, soldiers and the beaten of every player.
    fn of_match(m: &Match, g: &Game) -> Self {
        let mut all = Self::default();
        let last = g.tick / MINUTE;
        let shares = g.land_shares();
        // (the match counts points, the page shows percent: as many as they are now)
        let points: Vec<u32> = m.samples().iter().map(|s| s[Number::Land as usize]).collect();
        let known: Vec<_> = (1..=g.players.len() as u8)
            .map(|p| [Number::Land, Number::Settlers, Number::Soldiers, Number::Beaten].map(|n| m.chronicle().curve(p, n).collect::<Vec<_>>()))
            .collect();
        let minutes = |minute: u32| (u64::from(minute * MINUTE) * u64::from(m.tick_ms()) / 60_000) as u32;
        // (no ring goes back farther than its sixteen steps)
        for minute in last.saturating_sub(SLOTS as u32 * 15)..=last {
            let then = minutes(minute);
            let at = |curve: &[(u32, u32)]| curve.iter().rev().find(|c| c.0 <= then).map_or(0, |c| c.1);
            let of = |(p, [land, civilians, soldiers, kills]): (usize, &[Vec<(u32, u32)>; 4])| PlayerSample {
                land: (u64::from(at(land)) * u64::from(shares.get(p).copied().unwrap_or(0)) / u64::from(points.get(p).copied().unwrap_or(0).max(1))) as u32,
                civilians: at(civilians),
                soldiers: at(soldiers),
                kills: at(kills),
                ..PlayerSample::default()
            };
            all.push(&known.iter().enumerate().map(of).collect::<Vec<_>>());
        }
        all.last_tick = Some(g.tick);
        all
    }
}

/// Chart of one page: curves in control pixels (colour, points from the
/// oldest to the newest) and the cursor's x.
#[derive(Clone, Default)]
pub struct Graph {
    pub curves: Vec<([u8; 3], Vec<(i32, i32)>)>,
    pub cursor: Option<i32>,
}

impl Ui {
    /// Current figures of every player.
    pub(super) fn sample(&self, g: &Game, s: &Stats) -> Vec<PlayerSample> {
        use wusel_game::military::{warrior_type, wt};
        let n = g.players.len();
        let land = g.land_shares();
        let own = |player: u8| player == self.player && crate::options::on("ware_pages");
        (0..n)
            .map(|p| {
                let pl = p as u8 + 1;
                let mp = g.mil.players.get(p);
                let count = |f: &dyn Fn(u8) -> bool| -> u32 {
                    s.settlers
                        .iter()
                        .filter(|((o, t), _)| *o == pl && f(warrior_type(*t)))
                        .map(|(_, c)| c)
                        .sum()
                };
                PlayerSample {
                    land: land[p],
                    civilians: count(&|w| w == wt::NONE),
                    material: s.material.get(p).copied().unwrap_or(0),
                    soldiers: count(&|w| matches!(w, wt::SWORD | wt::BOW | wt::SPECIAL | wt::LEADER)),
                    kills: mp.map_or(0, |m| m.kills),
                    losses: mp.map_or(0, |m| m.losses),
                    buildings_lost: mp.map_or(0, |m| m.towers_lost),
                    goods: s.goods.get(p).cloned().unwrap_or_default(),
                    free: if own(pl) { (0..wusel_game::ids::good::COUNT as u8).map(|good| g.free_goods(pl, good)).collect() } else { Vec::new() },
                    made: if own(pl) { g.players[p].produced.clone() } else { Vec::new() },
                }
            })
            .collect()
    }

    /// Value of statistics page `c` in `mode` from a player's sample.
    pub(super) fn sample_value(&self, s: &PlayerSample, c: usize, mode: u8) -> u32 {
        match (c, mode) {
            (75, 0) => s.land,
            (75, 1) => s.civilians,
            (75, _) => s.material,
            (76, _) => s
                .goods
                .get(self.sel.stat_good as usize % 64)
                .copied()
                .unwrap_or(0),
            (28, 0) => s.soldiers,
            (28, 1) => s.kills,
            (28, 2) => s.losses,
            _ => s.buildings_lost,
        }
    }

    /// The match goes on from a savegame, with what that had for the curves.
    pub fn recall_history(&mut self, m: &Match, g: &Game, kept: &[u8]) {
        self.history = match History::from_bytes(kept, g.tick) {
            Some(kept) => kept,
            None if g.tick >= MINUTE => History::of_match(m, g),
            None => return,
        };
        self.history.start = Some((g.tick, self.history.rings.clone()));
    }

    /// Another view of the same match has it already.
    pub fn share_history(&mut self, other: &Ui) {
        self.history = other.history.clone();
    }

    /// For a savegame.
    pub fn kept_history(&self) -> Vec<u8> {
        self.history.to_bytes()
    }

    /// Sample at game tick 1 and every multiple of 840 ticks.
    pub fn record_history(&mut self, g: &Game) {
        let last = match self.history.last_tick {
            Some(t) if t <= g.tick => t,
            // new game or a savegame was loaded: start over
            _ => {
                self.history = History::default();
                if g.tick == 0 {
                    self.history.last_tick = Some(0);
                    return;
                }
                g.tick.saturating_sub(1)
            }
        };
        let due = (last < 1 && g.tick >= 1) || g.tick / MINUTE > last / MINUTE;
        self.history.last_tick = Some(g.tick);
        if !due {
            return;
        }
        let s = self.stats(g, true);
        let smp = self.sample(g, &s);
        self.history.push(&smp);
        self.history.all.insert(g.tick, smp);
    }

    /// The match is at another time now.
    pub fn history_at(&mut self, m: &Match, g: &Game) {
        if !self.history.go(g.tick) {
            let old = std::mem::take(&mut self.history);
            self.history = History { all: old.all, start: old.start, ..History::of_match(m, g) };
        }
    }

    /// The chart of page `c`/`mode` for the shown players (index, colour):
    /// the curves, the values at the cursor and the largest drawn value.
    pub(super) fn graph(
        &self,
        c: usize,
        mode: u8,
        players: &[(usize, [u8; 3])],
        max: f32,
        cursor: usize,
    ) -> Option<(Graph, Vec<i32>, u32)> {
        let ring = &self.history.rings[self.sel.stat_range as usize % 3];
        ring.at(15)?;
        let mut g = Graph::default();
        let mut at_cursor = vec![0i32; players.len()];
        let mut biggest = 0u32;
        for (pi, (p, col)) in players.iter().enumerate() {
            let mut pts = Vec::with_capacity(SLOTS);
            for k in 0..SLOTS {
                let v = ring
                    .at(k)
                    .and_then(|s| s.get(*p))
                    .map_or(0, |s| self.sample_value(s, c, mode));
                biggest = biggest.max(v);
                if k == cursor {
                    at_cursor[pi] = v as i32;
                }
                let x = (k as i32 * 299) / 15;
                let y = (178.0 - v as f32 * 178.0 / max).trunc() as i32;
                pts.push((x, y));
            }
            g.curves.push((*col, pts));
        }
        if !players.is_empty() {
            g.cursor = Some((cursor as i32 * 299) / 15);
        }
        Some((g, at_cursor, biggest))
    }

    /// Grid, curves (2 px, cut off at the top) and cursor in the control.
    pub(super) fn draw_graph(graph: &Graph, r: [f32; 4], white: &SpriteRef, batch: &mut Batch) {
        let grid = [50, 100, 50, 255];
        for x in (20..=280).step_by(20) {
            batch.push_rect(white, [r[0] + x as f32, r[1], 1.0, 180.0], grid);
        }
        for y in (20..=160).step_by(20) {
            batch.push_rect(white, [r[0], r[1] + y as f32, 300.0, 1.0], grid);
        }
        if let Some(x) = graph.cursor {
            batch.push_rect(white, [r[0] + x as f32, r[1], 1.0, 180.0], [255; 4]);
        }
        for (col, pts) in &graph.curves {
            let c = [col[0], col[1], col[2], 255];
            for w in pts.windows(2) {
                let ((x0, y0), (x1, y1)) = (w[0], w[1]);
                let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
                for i in 0..steps {
                    let x = x0 + (x1 - x0) * i / steps;
                    let y = y0 + (y1 - y0) * i / steps;
                    // the line and the same line 1 px lower; pixels at
                    // y ≤ 0 are skipped
                    for yy in [y, y + 1] {
                        if yy > 0 {
                            batch.push_rect(white, [r[0] + x as f32, r[1] + yy as f32, 1.0, 1.0], c);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minute(n: u32) -> Vec<PlayerSample> {
        vec![PlayerSample { land: n, goods: vec![n, 2 * n], ..PlayerSample::default() }]
    }

    #[test]
    fn a_savegame_has_the_curves() {
        let mut all = History::default();
        assert!(all.to_bytes().is_empty());
        (0..=100).for_each(|n| all.push(&minute(n)));
        all.last_tick = Some(100 * MINUTE + 7);
        let kept = all.to_bytes();
        assert_eq!(History::from_bytes(&kept, 100 * MINUTE + 7).as_ref(), Some(&all));
        // of another moment, damaged, or none
        assert_eq!(History::from_bytes(&kept, 99 * MINUTE), None);
        assert_eq!(History::from_bytes(&kept, 300 * MINUTE), None);
        assert_eq!(History::from_bytes(&kept[..kept.len() / 2], 100 * MINUTE + 7), None);
        assert_eq!(History::from_bytes(&[], 5), None);
    }

    /// Back in the match, also in one that goes on from a savegame.
    #[test]
    fn back_in_time() {
        let record = |h: &mut History, n: u32| {
            h.push(&minute(n));
            h.last_tick = Some(n * MINUTE);
            h.all.insert(n * MINUTE, minute(n));
        };
        let upto = |n: u32| {
            let mut h = History::default();
            (0..=n).for_each(|n| record(&mut h, n));
            h
        };
        let mut h = upto(90);
        assert!(h.go(40 * MINUTE + 5));
        assert_eq!((&h.rings, h.last_tick), (&upto(40).rings, Some(40 * MINUTE + 5)));
        // (the other way is still there)
        assert!(h.go(90 * MINUTE));
        assert_eq!(h.rings, upto(90).rings);

        let mut saved = History::from_bytes(&upto(30).to_bytes(), 30 * MINUTE).unwrap();
        saved.start = Some((30 * MINUTE, saved.rings.clone()));
        (31..=50).for_each(|n| record(&mut saved, n));
        assert!(saved.go(45 * MINUTE));
        assert_eq!(saved.rings, upto(45).rings);
        assert!(!saved.go(20 * MINUTE), "nothing is known of the time before the savegame");
    }

    /// An old savegame has no curves: the match tells what it knows.
    #[test]
    fn the_match_remembers_a_part() {
        use wusel_game::rules::Rules;
        let Some(d) = wusel_formats::install::find() else { return };
        let rules = std::sync::Arc::new(Rules::load(&d, false).unwrap());
        let map = wusel_formats::map::MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
        let mut m = Match::from(Game::from_map(&map, rules).unwrap());
        for _ in 0..3 * MINUTE + 20 {
            m.step(&[]);
        }
        let g = m.s4().unwrap();
        let all = History::of_match(&m, g);
        let own = |k: usize| &all.rings[0].at(k).unwrap()[0];
        assert_eq!(own(SLOTS - 1).land, g.land_shares()[0]);
        assert!(own(SLOTS - 1).civilians > 0 && own(SLOTS - 3).civilians > 0, "{all:?}");
        assert_eq!(all.last_tick, Some(g.tick));
        assert!(all.rings[0].at(0).unwrap().is_empty(), "nothing before the match");
    }
}
