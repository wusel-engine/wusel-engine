//! Statistics history and chart: three rings of 16 samples (15 minutes,
//! one hour, four hours), sampled at tick 1 and every minute; the
//! statistics pages (containers 28, 75, 76) draw them into a 300×180
//! owner-drawn control. Our own interface shows the whole match there ([`Whole`]) until somebody
//! chooses one of these periods, the original's begins with the last 15 minutes. The history belongs
//! to the screen, no rule asks for it; a savegame has it beside the match ([`crate::savegame::Desk::curves`]). Where it is missing (an old
//! savegame, a network match) the match's own chronicle knows a part of it.

use super::Ui;
use super::panels::Stats;
use crate::sprite::{Batch, SpriteRef};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wusel_game::game::{BEAT, Game};
use wusel_match::{Match, chronicle::Number};

/// Ticks per game minute.
pub const MINUTE: u32 = BEAT.minutes(1);
/// Samples per ring.
pub const SLOTS: usize = 16;
/// The period after those of the three rings: everything since the match began.
pub const WHOLE: u8 = 3;
/// So many steps the whole match has at most; then each of them becomes twice as long.
const STEPS: usize = 30;
/// So far is the newest sample from the left edge of the chart.
const LAST_X: i32 = 299;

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
    /// What was planned for nothing: of the local player, if they want to know.
    pub free: Vec<u32>,
    /// All that was ever made.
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

    /// So many minutes before the last one the sample at chart position k was written down last.
    pub(super) fn minutes_ago(&self, k: usize) -> u32 {
        match (SLOTS - 1).saturating_sub(k) as u32 {
            0 => 0,
            n => self.sub + 1 + (n - 1) * self.div.max(1),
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

/// The whole match, from its first minute to the last one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Whole {
    /// Minutes from one sample to the next, but for the newest, which is there from its own minute on.
    step: u32,
    kept: Vec<(u32, Vec<PlayerSample>)>,
}

impl Default for Whole {
    fn default() -> Self {
        Whole { step: 1, kept: Vec::new() }
    }
}

impl Whole {
    fn push(&mut self, minute: u32, now: &[PlayerSample]) {
        // (the newest one stays only if it is a whole step after the one before)
        if let [.., before, last] = &self.kept[..]
            && last.0 - before.0 < self.step
        {
            self.kept.pop();
        }
        while self.kept.last().is_some_and(|k| k.0 >= minute) {
            self.kept.pop();
        }
        self.kept.push((minute, now.to_vec()));
        while self.kept.len() > STEPS + 1 {
            self.step *= 2;
            let (step, mut before) = (self.step, None);
            self.kept.retain(|(at, _)| {
                let stays = *at == minute || before.is_none_or(|b| at - b >= step);
                if stays {
                    before = Some(*at);
                }
                stays
            });
        }
    }

    /// So many minutes are over.
    fn minutes(&self) -> u32 {
        self.kept.last().map_or(0, |k| k.0)
    }

    /// Read from a savegame.
    fn is_right(&self) -> bool {
        self.step > 0 && self.kept.len() <= STEPS + 1 && self.kept.is_sorted_by(|a, b| a.0 < b.0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct History {
    pub rings: [Ring; 3],
    pub(super) last_tick: Option<u32>,
    /// (In a savegame it follows after all this: older versions, which do not know it, read what is before it.)
    #[serde(skip)]
    whole: Whole,
    /// All samples by their tick, for whoever goes back in the match.
    #[serde(skip)]
    pub(super) all: BTreeMap<u32, Vec<PlayerSample>>,
    /// The tick of the savegame the match goes on from, and what was known then.
    #[serde(skip)]
    pub(super) start: Option<(u32, [Ring; 3], Whole)>,
}

impl Default for History {
    fn default() -> Self {
        History {
            rings: [Ring::new(0), Ring::new(3), Ring::new(15)],
            last_tick: None,
            whole: Whole::default(),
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
            _ => {
                let mut all = bincode::serialize(self).unwrap_or_default();
                all.extend(bincode::serialize(&self.whole).unwrap_or_default());
                wusel_net::msg::compress(&all)
            }
        }
    }

    /// That of a savegame made at this tick or just before. What an older version has kept lacks the whole match: see
    /// [`Self::complete`].
    fn from_bytes(bytes: &[u8], tick: u32) -> Option<Self> {
        let bytes = wusel_net::msg::decompress(bytes)?;
        let mut rest = &bytes[..];
        let mut all: Self = bincode::deserialize_from(&mut rest).ok()?;
        all.whole = bincode::deserialize(rest).ok().filter(Whole::is_right).unwrap_or_default();
        let whole = |r: &Ring| r.slots.len() == SLOTS && (-1..SLOTS as i32).contains(&r.head);
        let fits = all.last_tick.is_some_and(|t| t <= tick && tick - t < MINUTE);
        (fits && all.rings.iter().all(whole)).then_some(all)
    }

    /// What a player (from 0) had of every good so many full minutes ago, if that is known.
    pub(super) fn goods(&self, ago: usize, player: usize) -> Option<&[u32]> {
        let then = self.rings[0].at((SLOTS - 1).checked_sub(ago)?)?;
        then.get(player).map(|p| &p.goods[..])
    }

    /// The period that is shown, from its beginning to now: how far from the left edge, and what was there then.
    pub(super) fn points(&self, range: u8) -> Vec<(i32, Option<&Vec<PlayerSample>>)> {
        match self.rings.get(usize::from(range)) {
            Some(ring) => (0..SLOTS).map(|k| (k as i32 * LAST_X / (SLOTS as i32 - 1), ring.at(k))).collect(),
            None => {
                let last = self.whole.minutes();
                let x = |at: u32| if last == 0 { LAST_X } else { (u64::from(at) * LAST_X as u64 / u64::from(last)) as i32 };
                self.whole.kept.iter().map(|(at, s)| (x(*at), Some(s))).collect()
            }
        }
    }

    /// How many minutes the whole match has so far.
    pub(super) fn minutes(&self) -> u32 {
        self.whole.minutes()
    }

    /// This minute of the match is over.
    fn push(&mut self, minute: u32, now: &[PlayerSample]) {
        self.push_rings(now);
        self.whole.push(minute, now);
    }

    fn push_rings(&mut self, now: &[PlayerSample]) {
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
        let (from, rings, whole) = match &self.start {
            Some(start) if start.0 > tick => return false,
            Some(start) => (start.0 + 1, start.1.clone(), start.2.clone()),
            None => (0, Self::default().rings, Whole::default()),
        };
        let mut then = History { rings, whole, last_tick: Some(tick), ..History::default() };
        // (back at the savegame's own tick there is nothing after it: `from..=tick` would end before it begins)
        self.all.range(from..).take_while(|(t, _)| **t <= tick).for_each(|(t, s)| then.push(t / MINUTE, s));
        (self.rings, self.whole, self.last_tick) = (then.rings, then.whole, then.last_tick);
        true
    }

    /// What the match itself remembers of each minute: land, settlers, soldiers and the beaten of every player.
    fn told(m: &Match, g: &Game) -> impl Fn(u32) -> Vec<PlayerSample> + use<> {
        let shares = g.land_shares();
        // (the match counts points, the page shows percent: as many as they are now)
        let points: Vec<u32> = m.samples().iter().map(|s| s[Number::Land as usize]).collect();
        let known: Vec<_> = (1..=g.players.len() as u8)
            .map(|p| [Number::Land, Number::Settlers, Number::Soldiers, Number::Beaten].map(|n| m.chronicle().curve(p, n).collect::<Vec<_>>()))
            .collect();
        move |minute| {
            let at = |curve: &[(u32, u32)]| curve.iter().rev().find(|c| c.0 <= minute).map_or(0, |c| c.1);
            let of = |(p, [land, civilians, soldiers, kills]): (usize, &[Vec<(u32, u32)>; 4])| PlayerSample {
                land: (u64::from(at(land)) * u64::from(shares.get(p).copied().unwrap_or(0)) / u64::from(points.get(p).copied().unwrap_or(0).max(1))) as u32,
                civilians: at(civilians),
                soldiers: at(soldiers),
                kills: at(kills),
                ..PlayerSample::default()
            };
            known.iter().enumerate().map(of).collect()
        }
    }

    /// All of it as far as the match itself remembers.
    fn of_match(m: &Match, g: &Game) -> Self {
        let (told, last) = (Self::told(m, g), g.tick / MINUTE);
        let mut all = Self { last_tick: Some(g.tick), ..Self::default() };
        // (no ring goes back farther than its sixteen steps)
        (last.saturating_sub(SLOTS as u32 * 15)..=last).for_each(|minute| all.push_rings(&told(minute)));
        (0..=last).for_each(|minute| all.whole.push(minute, &told(minute)));
        all
    }

    /// A savegame of an older version has the last four hours, in steps that get longer: the whole match is made of
    /// them, and before them of what the match itself remembers.
    fn complete(&mut self, told: impl Fn(u32) -> Vec<PlayerSample>) {
        if !self.whole.kept.is_empty() {
            return;
        }
        let last = self.last_tick.unwrap_or(0) / MINUTE;
        let mut seen = BTreeMap::new();
        for ring in &self.rings {
            for k in 0..SLOTS {
                if let (Some(s), Some(at)) = (ring.at(k).filter(|s| !s.is_empty()), last.checked_sub(ring.minutes_ago(k))) {
                    seen.entry(at).or_insert(s);
                }
            }
        }
        let first = seen.keys().next().copied().unwrap_or(last + 1);
        let mut whole = Whole::default();
        (0..first).for_each(|minute| whole.push(minute, &told(minute)));
        seen.into_iter().for_each(|(minute, s)| whole.push(minute, s));
        self.whole = whole;
    }
}

/// Chart of one page: curves in control pixels (colour, points from the
/// oldest to the newest) and the cursor's x.
#[derive(Clone, Default)]
pub struct Graph {
    pub curves: Vec<([u8; 3], Vec<(i32, i32)>)>,
    pub cursor: Option<i32>,
    /// Which of them is the player's own.
    pub own: Option<usize>,
}

/// So large is the chart, and so thick a curve in our own interface.
const SIZE: (f32, f32) = (300.0, 180.0);
const THICK: f32 = 2.0;
/// A dot on a curve: how wide each of its lines is.
const DOT: [f32; 7] = [3.0, 5.0, 7.0, 7.0, 7.0, 5.0, 3.0];

/// A curve as upright pieces, each a pixel wide: together they have no steps and no gaps, however steep it is. What
/// is above the chart is cut off.
fn pieces(pts: &[(i32, i32)], thick: f32) -> Vec<[f32; 4]> {
    let mut all = Vec::new();
    for w in pts.windows(2) {
        let [(x0, y0), (x1, y1)] = [w[0], w[1]].map(|p| (p.0 as f32, p.1 as f32));
        let each = (y1 - y0) / (x1 - x0).max(1.0);
        for n in 0..(w[1].0 - w[0].0).max(0) {
            let (a, b) = (y0 + each * n as f32, y0 + each * (n + 1) as f32);
            let top = (a.min(b) - thick / 2.0).max(0.0);
            let end = (a.max(b) + thick / 2.0).min(SIZE.1);
            if end > top {
                all.push([x0 + n as f32, top, 1.0, end - top]);
            }
        }
    }
    all
}

/// The colour of a player as it can be seen on a dark ground.
fn bright(c: [u8; 3]) -> [u8; 3] {
    const LEAST: u32 = 96;
    let light = (2126 * u32::from(c[0]) + 7152 * u32::from(c[1]) + 722 * u32::from(c[2])) / 10_000;
    let lack = LEAST.saturating_sub(light);
    c.map(|v| (u32::from(v) + (255 - u32::from(v)) * lack / (255 - light).max(1)) as u8)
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
                    made: g.players[p].produced.clone(),
                }
            })
            .collect()
    }

    /// Whether a sample says anything about this page: what the match itself remembers is only a part.
    fn sample_knows(s: &PlayerSample, c: usize, mode: u8) -> bool {
        !s.goods.is_empty() || matches!((c, mode), (75, 0 | 1) | (28, 0 | 1))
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
            Some(mut kept) => {
                kept.complete(History::told(m, g));
                kept
            }
            None if g.tick >= MINUTE => History::of_match(m, g),
            None => return,
        };
        self.history.start = Some((g.tick, self.history.rings.clone(), self.history.whole.clone()));
    }

    /// Another view of the same match has it already.
    pub fn share_history(&mut self, other: &Ui) {
        self.history = other.history.clone();
    }

    /// For a savegame.
    pub fn kept_history(&self) -> Vec<u8> {
        self.history.to_bytes()
    }

    /// Sample at game tick 1 and every full minute.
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
        let s = self.stats(g, 0, true);
        let smp = self.sample(g, &s);
        self.history.push(g.tick / MINUTE, &smp);
        self.history.all.insert(g.tick, smp);
    }

    /// The match is at another time now.
    pub fn history_at(&mut self, m: &Match, g: &Game) {
        if !self.history.go(g.tick) {
            let old = std::mem::take(&mut self.history);
            self.history = History { all: old.all, start: old.start, ..History::of_match(m, g) };
        }
    }

    /// The chart of page `c`/`mode` for those that are shown (the indexes of a player, or of all
    /// in a team, and the colour): the curves, the values at the cursor (so many samples `back`) and the largest drawn
    /// value.
    pub(super) fn graph(
        &self,
        c: usize,
        mode: u8,
        players: &[(Vec<usize>, [u8; 3])],
        max: f32,
        back: usize,
    ) -> Option<(Graph, Vec<i32>, u32)> {
        self.history.rings[0].at(SLOTS - 1)?;
        let points = self.history.points(self.sel.stat_range);
        let cursor = points.len().checked_sub(1)?.saturating_sub(back);
        let mut g = Graph::default();
        let mut at_cursor = vec![0i32; players.len()];
        let mut biggest = 0u32;
        let ours = crate::flat::is_ours();
        let own = usize::from(self.player).checked_sub(1);
        g.own = players.iter().position(|(p, _)| own.is_some_and(|own| p[..] == [own]));
        for (pi, (p, col)) in players.iter().enumerate() {
            let mut pts = Vec::with_capacity(points.len());
            for (k, (x, sample)) in points.iter().enumerate() {
                let known = sample.filter(|s| p.iter().filter_map(|p| s.get(*p)).any(|s| !ours || Self::sample_knows(s, c, mode)));
                // (in our own interface a curve begins where something is known)
                if ours && known.is_none() {
                    continue;
                }
                let of = |s: &Vec<PlayerSample>| p.iter().filter_map(|p| s.get(*p)).map(|s| self.sample_value(s, c, mode)).sum::<u32>();
                let v: u32 = known.map_or(0, of);
                biggest = biggest.max(v);
                if k == cursor {
                    at_cursor[pi] = v as i32;
                }
                let y = (178.0 - v as f32 * 178.0 / max).trunc() as i32;
                pts.push((*x, y));
            }
            g.curves.push((*col, pts));
        }
        if !players.is_empty() {
            g.cursor = Some(points[cursor].0);
        }
        Some((g, at_cursor, biggest))
    }

    /// The same in the look of our menus: a dark ground, few lines behind the curves, and a dot on each where the
    /// numbers beside them are read. The player's own lies over the others.
    fn draw_our_graph(graph: &Graph, r: [f32; 4], white: &SpriteRef, batch: &mut Batch) {
        let coat = crate::flat::of(Some(wusel_match::GameId::S4));
        let mut fill = |[x, y, w, h]: [f32; 4], c: [u8; 4]| batch.push_rect(white, [r[0] + x, r[1] + y, w, h], c);
        let solid = |c: [u8; 3], a: u8| [c[0], c[1], c[2], a];
        let ground = [coat.ground[0], coat.ground[1], coat.ground[2]];
        fill([0.0, 0.0, SIZE.0, SIZE.1], solid(ground, 255));
        for part in 1..4 {
            fill([0.0, SIZE.1 * part as f32 / 4.0, SIZE.0, 1.0], solid(coat.quiet, 40));
        }
        // (below it stands which time that is)
        fill([SIZE.0 / 2.0, 0.0, 1.0, SIZE.1], solid(coat.quiet, 40));
        fill([0.0, SIZE.1 - 1.0, SIZE.0, 1.0], solid(coat.quiet, 110));
        if let Some(x) = graph.cursor {
            fill([x as f32, 0.0, 1.0, SIZE.1], solid(coat.ink, 150));
        }
        let own = graph.own.filter(|n| *n < graph.curves.len());
        for n in (0..graph.curves.len()).filter(|n| Some(*n) != own).chain(own) {
            let (color, pts) = &graph.curves[n];
            let color = bright(*color);
            // (where two cross one sees which is above the other)
            pieces(pts, THICK + 2.0).into_iter().for_each(|p| fill(p, solid(ground, 150)));
            pieces(pts, THICK).into_iter().for_each(|p| fill(p, solid(color, 255)));
        }
        for n in (0..graph.curves.len()).filter(|n| Some(*n) != own).chain(own) {
            let (color, pts) = &graph.curves[n];
            let Some((x, y)) = pts.iter().find(|p| Some(p.0) == graph.cursor && p.1 >= 0) else { continue };
            for (more, c) in [(1.0, solid(ground, 255)), (0.0, solid(bright(*color), 255))] {
                for (i, wide) in DOT.iter().enumerate() {
                    let (w, top) = (wide + 2.0 * more, *y as f32 - 3.0 + i as f32 - more);
                    let (left, right) = ((*x as f32 + 0.5 - w / 2.0).max(0.0), (*x as f32 + 0.5 + w / 2.0).min(SIZE.0));
                    let (top, end) = (top.max(0.0), (top + 1.0 + 2.0 * more).min(SIZE.1));
                    if end > top {
                        fill([left, top, right - left, end - top], c);
                    }
                }
            }
        }
    }

    /// Grid, curves (2 px, cut off at the top) and cursor in the control.
    pub(super) fn draw_graph(graph: &Graph, r: [f32; 4], white: &SpriteRef, batch: &mut Batch) {
        if crate::flat::is_ours() {
            return Self::draw_our_graph(graph, r, white, batch);
        }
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

    /// Without steps, without gaps, and nothing of it is outside of the chart.
    #[test]
    fn a_curve_is_one_line() {
        let all = pieces(&[(0, 100), (19, 100), (39, 20), (59, -60)], THICK);
        assert_eq!(all[0], [0.0, 99.0, 1.0, 2.0]);
        for w in all.windows(2) {
            assert_eq!(w[0][0] + 1.0, w[1][0]);
            assert!(w[1][1] <= w[0][1] + w[0][3] && w[0][1] <= w[1][1] + w[1][3], "a gap at {}", w[1][0]);
        }
        assert!(all.iter().all(|p| p[1] >= 0.0 && p[3] > 0.0 && p[1] + p[3] <= SIZE.1));
        assert!(all.last().unwrap()[0] < 59.0, "above the chart there is nothing");
        assert!(pieces(&[(0, 5)], THICK).is_empty() && pieces(&[], THICK).is_empty());
    }

    #[test]
    fn dark_colours_can_be_seen() {
        let light = |c: [u8; 3]| (2126 * u32::from(c[0]) + 7152 * u32::from(c[1]) + 722 * u32::from(c[2])) / 10_000;
        for c in super::super::tables::PLAYER_COLORS {
            assert!(light(bright(c)) >= 94, "{c:?}");
        }
        assert_eq!(bright([255, 255, 0]), [255, 255, 0], "what is light enough stays");
    }

    #[test]
    fn a_savegame_has_the_curves() {
        let mut all = History::default();
        assert!(all.to_bytes().is_empty());
        (0..=100).for_each(|n| all.push(n, &minute(n)));
        all.last_tick = Some(100 * MINUTE + 7);
        let kept = all.to_bytes();
        assert_eq!(History::from_bytes(&kept, 100 * MINUTE + 7).as_ref(), Some(&all));
        // what there was of every good five minutes ago is still known, but nothing of others or longer ago
        let again = History::from_bytes(&kept, 100 * MINUTE + 7).unwrap();
        assert_eq!([0, 5, 15].map(|ago| again.goods(ago, 0)), [Some(&[100, 200][..]), Some(&[95, 190][..]), Some(&[85, 170][..])]);
        assert_eq!([again.goods(5, 1), again.goods(16, 0), History::default().goods(0, 0)], [None; 3]);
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
            h.push(n, &minute(n));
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
        assert_eq!(h.whole, upto(40).whole);
        // (the other way is still there)
        assert!(h.go(90 * MINUTE));
        assert_eq!(h.rings, upto(90).rings);

        let mut saved = History::from_bytes(&upto(30).to_bytes(), 30 * MINUTE).unwrap();
        saved.start = Some((30 * MINUTE, saved.rings.clone(), saved.whole.clone()));
        (31..=50).for_each(|n| record(&mut saved, n));
        assert!(saved.go(45 * MINUTE));
        assert_eq!((&saved.rings, &saved.whole), (&upto(45).rings, &upto(45).whole));
        assert!(saved.go(30 * MINUTE), "the very moment of the savegame");
        assert_eq!((&saved.rings, saved.last_tick), (&upto(30).rings, Some(30 * MINUTE)));
        assert!(saved.go(50 * MINUTE));
        assert_eq!(saved.rings, upto(50).rings);
        assert!(!saved.go(20 * MINUTE), "nothing is known of the time before the savegame");
    }

    /// It goes from the first minute to the last one, in few steps, however long the match is.
    #[test]
    fn the_whole_match_is_shown() {
        let mut h = History::default();
        for n in 0..=700 {
            h.push(n, &minute(n));
            let points = h.points(WHOLE);
            let land: Vec<u32> = points.iter().map(|p| p.1.unwrap()[0].land).collect();
            assert!(points.len() <= STEPS + 1 && (n < 30 || points.len() > STEPS / 2), "{n}: {land:?}");
            assert_eq!((land[0], land.last(), h.minutes()), (0, Some(&n), n));
            assert!(points.is_sorted_by(|a, b| a.0 < b.0) && points.last().unwrap().0 == LAST_X, "{n}");
            assert!(n == 0 || points[0].0 == 0);
            // (every step is as long as the others, but for the last one)
            let steps: Vec<u32> = land.windows(2).map(|w| w[1] - w[0]).collect();
            assert!(steps.iter().rev().skip(1).all(|s| *s == steps[0]), "{n}: {steps:?}");
        }
        // the other periods are as they were
        let hour: Vec<i32> = h.points(1).iter().map(|p| p.0).collect();
        assert_eq!((hour.len(), hour[0], hour[7], hour[15]), (SLOTS, 0, 139, 299));
        let quarter: Vec<u32> = h.points(0).iter().map(|p| p.1.unwrap()[0].land).collect();
        assert_eq!(quarter, (685..=700).collect::<Vec<_>>());
    }

    /// One of a version that kept only the three periods: what they do not reach the match tells.
    #[test]
    fn an_older_savegame_has_the_whole_match() {
        let mut all = History::default();
        (0..=300).for_each(|n| all.push(n, &minute(n)));
        all.last_tick = Some(300 * MINUTE);
        let old = wusel_net::msg::compress(&bincode::serialize(&all).unwrap());
        let mut again = History::from_bytes(&old, 300 * MINUTE).unwrap();
        assert_eq!((&again.rings, again.minutes()), (&all.rings, 0));
        again.complete(|n| vec![PlayerSample { land: n, ..PlayerSample::default() }]);
        let points = again.points(WHOLE);
        let land: Vec<u32> = points.iter().map(|p| p.1.unwrap()[0].land).collect();
        assert!(land[0] == 0 && *land.last().unwrap() == 300 && land.is_sorted() && land.len() > STEPS / 2, "{land:?}");
        // what was made is known as far back as the savegame knew it
        let knows = |p: &(i32, Option<&Vec<PlayerSample>>)| Ui::sample_knows(&p.1.unwrap()[0], 76, 0);
        assert!(!knows(&points[0]) && knows(points.last().unwrap()));
        // a newer one is read as it is, and an older version reads the part it knows
        let new = History::from_bytes(&all.to_bytes(), 300 * MINUTE).unwrap();
        assert_eq!(new, all);
        let known: History = bincode::deserialize(&wusel_net::msg::decompress(&all.to_bytes()).unwrap()).unwrap();
        assert_eq!((known.rings, known.last_tick), (all.rings, all.last_tick));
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
        assert_eq!((all.minutes(), all.points(WHOLE).len()), (3, 4));
    }
}
