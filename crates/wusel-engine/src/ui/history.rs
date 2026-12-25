//! Statistics history and chart: three rings of 16 samples (15 minutes,
//! one hour, four hours), sampled at tick 1 and every 840 ticks; the
//! statistics pages (containers 28, 75, 76) draw them into a 300×180
//! owner-drawn control. The history is client state (not saved).

use super::Ui;
use std::collections::BTreeMap;
use super::panels::Stats;
use crate::sprite::{Batch, SpriteRef};
use wusel_game::game::Game;

/// Ticks per game minute.
pub const MINUTE: u32 = 840;
/// Samples per ring.
pub const SLOTS: usize = 16;

#[derive(Clone, Default)]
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

#[derive(Clone)]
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

#[derive(Clone)]
pub struct History {
    pub rings: [Ring; 3],
    last_tick: Option<u32>,
    /// All samples by their tick, for whoever goes back in the match.
    all: BTreeMap<u32, Vec<PlayerSample>>,
}

impl Default for History {
    fn default() -> Self {
        History {
            rings: [Ring::new(0), Ring::new(3), Ring::new(15)],
            last_tick: None,
            all: BTreeMap::new(),
        }
    }
}

impl History {
    fn push(&mut self, sample: &[PlayerSample]) {
        for r in self.rings.iter_mut() {
            r.sub += 1;
            if r.sub >= r.div || r.head == -1 {
                r.sub = 0;
                r.head = (r.head + 1) % SLOTS as i32;
            }
            r.slots[r.head as usize] = sample.to_vec();
        }
    }

    /// The match is at this tick now.
    fn go(&mut self, tick: u32) {
        let mut then = History { last_tick: Some(tick), ..History::default() };
        self.all.range(..=tick).for_each(|(_, s)| then.push(s));
        then.all = std::mem::take(&mut self.all);
        *self = then;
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
    pub fn history_at(&mut self, tick: u32) {
        self.history.go(tick);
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
