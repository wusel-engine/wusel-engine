//! Fog of war for one viewing player.
//!
//! Fog is cosmetic and computed for the local player only, so it is not part
//! of `Game` (not saved, not hashed): the client owns a [`Fog`] and calls
//! [`Fog::update`] once per tick. Values 0..7: 0 visible, 1–2 visible edge,
//! 3–6 dim (explored), 7 never explored; visible ⇔ value < 3.

use crate::entity::Kind;
use crate::game::Game;
use crate::grid::{DIRS, Pos, Spiral};
use crate::military::{bt, warrior_type};
use crate::world::{Edge, World};
use wusel_threads::pieces::Pieces;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Fog {
    pub player: u8,
    /// Allies reveal for us (unless "allies don't reveal" is set).
    pub allies_reveal: bool,
    pub(crate) w: i32,
    pub(crate) h: i32,
    /// Static value S (territory), per cell.
    stat: Vec<u8>,
    /// Dynamic value D (units, buildings) of the running cycle.
    dynamic: Vec<u8>,
    /// Displayed value and the previous one (for cross-fading).
    pub shown: Vec<u8>,
    pub previous: Vec<u8>,
    /// Position in the 40-tick cycle.
    phase: u32,
    /// Bumped whenever `shown` changes (renderer refresh).
    pub version: u64,
    /// `Tutorial.RWM`: the request, the latched flag and the cycles run
    /// with it latched. Not saved: loading clears it.
    #[serde(skip)]
    rwm_request: bool,
    #[serde(skip)]
    rwm: bool,
    #[serde(skip)]
    rwm_cycles: u32,
    /// What `stat` was made from.
    #[serde(skip)]
    made_from: Option<MadeFrom>,
}

/// The land and whose of it is seen (by owner).
#[derive(Clone)]
struct MadeFrom {
    owner: Pieces<u8>,
    seen: [bool; 256],
}

/// So far the land of a player is seen beyond its border.
const EDGE: i32 = 6;
/// Rows of the map that one thread works on at a time.
const ROWS: usize = 64;

/// Brings the static layer up to date. Only rows near land that has got another owner are worked
/// out again: on a large map that is hardly ever more than some of them.
fn follow_land(stat: &mut Vec<u8>, made_from: &mut Option<MadeFrom>, w: &World, seen: [bool; 256]) {
    let wide = w.w.max(1) as usize;
    let rows = w.cells().div_ceil(wide);
    // (on land without an end what is beside a row may be far away in the list)
    let at_once = if w.edge == Edge::End { ROWS } else { rows.max(1) };
    let mut stale = vec![true; rows.div_ceil(at_once)];
    match made_from.as_mut().filter(|m| m.seen == seen && m.owner.len() == w.owner.len() && stat.len() == w.cells()) {
        Some(m) => {
            stale.fill(false);
            for (i, _, _) in m.owner.differences(&w.owner) {
                let (y, reach) = (i / wide, EDGE as usize + 1);
                stale[y.saturating_sub(reach) / at_once..=(y + reach).min(rows - 1) / at_once].fill(true);
            }
            m.owner.clone_from(&w.owner);
        }
        None => {
            *stat = vec![7; w.cells()];
            *made_from = Some(MadeFrom { owner: w.owner.clone(), seen });
        }
    }
    let mut parts: Vec<(usize, &mut [u8])> = stat.chunks_mut(at_once * wide).enumerate().filter(|(n, _)| stale[*n]).collect();
    wusel_threads::pool::each(&mut parts, |_, (n, part)| static_rows(w, &seen, *n * at_once, part));
}

/// Works out some rows, from `first` on: 0 on land that is seen, and beyond its border more with
/// every step.
fn static_rows(w: &World, seen: &[bool; 256], first: usize, part: &mut [u8]) {
    part.fill(7);
    let first = first as i32;
    let rows = first..first + (part.len() / w.w.max(1) as usize) as i32;
    let ours = |p: Pos| seen[usize::from(w.owner[w.idx(p)])];
    let begin = (first * w.w) as usize;
    let mut least = |p: Pos, value: u8| {
        if w.inside(p)
            && let Some(v) = w.idx(p).checked_sub(begin).and_then(|i| part.get_mut(i))
        {
            *v = (*v).min(value);
        }
    };
    let sp = Spiral::get();
    // (land in the rows beside these is seen from there too)
    for y in (rows.start - EDGE - 1).max(0)..(rows.end + EDGE + 1).min(w.h) {
        for x in 0..w.w {
            let p = Pos::new(x, y);
            if !ours(p) {
                continue;
            }
            least(p, 0);
            let mut edge = false;
            for &(dx, dy) in &DIRS {
                let q = p.offset(dx, dy);
                if w.inside(q) && !ours(q) {
                    least(q, 1);
                    edge = true;
                }
            }
            if edge {
                for e in &sp.entries[sp.first(2)..=sp.last(EDGE as usize)] {
                    least(p.offset(e.dx as i32, e.dy as i32), e.ring);
                }
            }
        }
    }
}

impl Fog {
    pub fn new(g: &Game, player: u8) -> Fog {
        let n = g.world.cells();
        let mut f = Fog {
            player,
            allies_reveal: true,
            w: g.world.w,
            h: g.world.h,
            stat: vec![7; n],
            dynamic: vec![7; n],
            shown: vec![7; n],
            previous: vec![7; n],
            phase: 0,
            version: 0,
            rwm_request: false,
            rwm: false,
            rwm_cycles: 0,
            made_from: None,
        };
        f.compute_static(g);
        f.dynamic.clone_from(&f.stat);
        // a first full dynamic pass so the start view is right
        for slice in 0..32 {
            f.reveal_slice(g, slice);
        }
        for i in 0..n {
            f.shown[i] = f.dynamic[i];
        }
        f.previous.clone_from(&f.shown);
        f.dynamic.clone_from(&f.stat);
        f
    }

    /// The match is at another time now: who sees what is as it is there, and what was seen stays
    /// known.
    pub fn renew(&mut self, g: &Game) {
        if self.rwm {
            return;
        }
        let before = std::mem::replace(self, Fog::new(g, self.player));
        if before.shown.len() == self.shown.len() {
            for (now, was) in self.shown.iter_mut().zip(&before.shown).filter(|(_, was)| **was < 7) {
                *now = (*now).min((*was).max(3));
            }
            self.previous.clone_from(&self.shown);
        }
        (self.version, self.allies_reveal, self.rwm_request) = (before.version + 1, before.allies_reveal, before.rwm_request);
    }

    /// These places have been explored before, whoever remembers it.
    pub fn know(&mut self, known: impl IntoIterator<Item = Pos>) {
        for p in known {
            if (0..self.w).contains(&p.x) && (0..self.h).contains(&p.y) {
                let i = (p.y * self.w + p.x) as usize;
                self.shown[i] = self.shown[i].min(3);
                self.previous[i] = self.previous[i].min(3);
            }
        }
        self.version += 1;
    }

    fn sees_for_us(&self, g: &Game, owner: u8) -> bool {
        owner == self.player
            || (self.allies_reveal && owner != 0 && g.alliance(owner) == g.alliance(self.player))
    }

    /// Cell is currently visible (value < 3).
    pub fn visible(&self, p: Pos) -> bool {
        self.value(p) < 3
    }

    pub fn value(&self, p: Pos) -> u8 {
        if p.x < 0 || p.y < 0 || p.x >= self.w || p.y >= self.h {
            return 7;
        }
        self.shown[(p.y * self.w + p.x) as usize]
    }

    /// Static layer from territory.
    fn compute_static(&mut self, g: &Game) {
        let seen = std::array::from_fn(|owner| self.sees_for_us(g, owner as u8));
        follow_land(&mut self.stat, &mut self.made_from, &g.world, seen);
    }

    /// Lower D around every revealing entity of id slice `slice`.
    fn reveal_slice(&mut self, g: &Game, slice: u32) {
        let mut spots: Vec<(Pos, i32)> = Vec::new();
        for e in g.entities.iter() {
            if !e.alive || e.id as u32 % 32 != slice {
                continue;
            }
            // The Dark Tribe has no land: whoever plays it sees its temple by this. Others see
            // one only while it strikes them (`Game::show_temple`).
            if matches!(&e.kind, Kind::Building(b) if b.site.is_none()
                && crate::dark::is_dark_temple(e.tribe, b.btype))
            {
                if e.owner == self.player {
                    spots.push((e.pos, crate::dark::TEMPLE_SEEN));
                }
                continue;
            }
            if !self.sees_for_us(g, e.owner) {
                continue;
            }
            let r = match &e.kind {
                Kind::Settler(s) if s.stype == crate::dark::MANAKOPTER => 20,
                Kind::Settler(s) => {
                    let wt = warrior_type(s.stype);
                    if wt == 0 || wt == crate::military::wt::DOOR || !g.on_map(e.id) {
                        continue;
                    }
                    g.numbers().view.get(usize::from(s.stype)).copied().unwrap_or(15)
                }
                Kind::Building(b) if b.site.is_none() => match b.btype {
                    bt::LOOKOUT => g.numbers().lookout_sight,
                    bt::SMALL_TOWER | bt::BIG_TOWER | bt::CASTLE => {
                        if !g.mil.towers.get(&e.id).is_some_and(|t| t.occupied) {
                            continue;
                        }
                        match b.btype {
                            bt::SMALL_TOWER => 35,
                            bt::BIG_TOWER => 40,
                            _ => 45,
                        }
                    }
                    31 | 32 | 52..=63 | 76..=79 => 20,
                    _ => continue,
                },
                Kind::Vehicle(v) if v.ready() && v.aboard == 0 => g.numbers().vehicle_view.get(usize::from(v.vtype)).copied().unwrap_or(20),
                _ => continue,
            };
            spots.push((e.pos, r));
        }
        self.dark_sight(g, slice);
        if slice == 0 {
            for &(p, owner, until) in &g.mil.fog_spots {
                if until > g.tick && self.sees_for_us(g, owner) {
                    spots.push((p, 35));
                }
            }
            // (soldiers, ships and lookouts of players of other games)
            spots.extend(g.guest_eyes.iter().filter(|e| self.sees_for_us(g, e.owner)).map(|e| (e.at, e.radius)));
            spots.extend(g.revealed.iter().filter(|r| r.until > g.tick && self.sees_for_us(g, r.player)).map(|r| (r.at, r.radius)));
        }
        let sp = Spiral::get();
        let w = &g.world;
        for (p, r) in spots {
            if r + 6 > crate::grid::SPIRAL_MAX_RING {
                for j in 0..w.cells() {
                    self.dynamic[j] = self.dynamic[j].min((w.pos(j).dist(p) - r).clamp(0, 255) as u8);
                }
                continue;
            }
            let last = (r + 6) as usize;
            for e in sp.up_to(last) {
                let q = p.offset(e.dx as i32, e.dy as i32);
                if !w.inside(q) {
                    continue;
                }
                let j = w.idx(q);
                let v = (e.ring as i32 - r).max(0) as u8;
                self.dynamic[j] = self.dynamic[j].min(v);
            }
        }
    }

    /// The Dark Tribe that is a tribe of its own sees all dark land but that of an enemy who is one,
    /// too. (Its own is in the static layer already.) One of 32 parts of the map, by rows.
    fn dark_sight(&mut self, g: &Game, slice: u32) {
        let sees = |p: u8| g.dark_full(p) && self.sees_for_us(g, p);
        if !(1..=g.players.len() as u8).any(sees) {
            return;
        }
        let w = &g.world;
        let rows = (w.h + 31) / 32;
        let shows: [bool; 256] = std::array::from_fn(|o| {
            let o = o as u8;
            !self.sees_for_us(g, o) && !(g.enemies(self.player, o) && g.dark_full(o))
        });
        let seen = |p: Pos| {
            let i = w.idx(p);
            w.flags[i] & crate::world::flag::DARK != 0 && shows[usize::from(w.owner[i])]
        };
        let sp = Spiral::get();
        for y in slice as i32 * rows..((slice as i32 + 1) * rows).min(w.h) {
            for p in (0..w.w).map(|x| Pos::new(x, y)).filter(|&p| seen(p)) {
                let i = w.idx(p);
                self.dynamic[i] = 0;
                if !DIRS.iter().any(|&(dx, dy)| w.inside(p.offset(dx, dy)) && !seen(p.offset(dx, dy))) {
                    continue;
                }
                for e in sp.up_to(EDGE as usize) {
                    let q = p.offset(e.dx.into(), e.dy.into());
                    if w.inside(q) {
                        let j = w.idx(q);
                        self.dynamic[j] = self.dynamic[j].min(e.ring);
                    }
                }
            }
        }
    }

    /// One tick of the 40-tick fog cycle: 32 reveal slices, then 8 display bands.
    pub fn update(&mut self, g: &Game) {
        if (g.world.w, g.world.h) != (self.w, self.h) {
            *self = Fog::new(g, self.player);
            return;
        }
        let ph = self.phase;
        if ph == 0 && self.rwm != self.rwm_request {
            // the reveal request is latched at a cycle boundary
            self.rwm = self.rwm_request;
            self.rwm_cycles = 0;
        }
        if self.rwm && self.rwm_cycles >= 2 {
            // fully revealed: the fog stays frozen
            self.phase = (ph + 1) % 40;
            return;
        }
        if ph == 0 && !self.rwm {
            self.compute_static(g);
            self.dynamic.clone_from(&self.stat);
        }
        if ph < 32 {
            if self.rwm {
                // full bright for this slice's rows
                let rows = (self.h + 31) / 32;
                let (y0, y1) = ((ph as i32 * rows).min(self.h), ((ph as i32 + 1) * rows).min(self.h));
                self.dynamic[(y0 * self.w) as usize..(y1 * self.w) as usize].fill(0);
            } else {
                self.reveal_slice(g, ph);
            }
        } else {
            let band = (ph - 32) as i32;
            let rows = (self.h + 7) / 8;
            let (y0, y1) = (band * rows, ((band + 1) * rows).min(self.h));
            // (without a branch, so that many cells are done at once)
            let cells = (y0.min(y1) * self.w) as usize..(y1 * self.w) as usize;
            let now = self.shown[cells.clone()].iter_mut().zip(&mut self.previous[cells.clone()]).zip(&self.dynamic[cells]);
            let mut changed = 0;
            for ((shown, previous), &d) in now {
                let prev = *shown;
                let new = if prev < 7 { d.min(prev.max(3)) } else { d };
                (*previous, *shown) = (prev, new);
                changed += u64::from(new != prev);
            }
            self.version += changed;
        }
        if ph == 39 && self.rwm {
            self.rwm_cycles += 1;
        }
        self.phase = (ph + 1) % 40;
    }

    /// `Tutorial.RWM(f)`: reveal the whole map (on) or return to normal fog,
    /// taking effect at the next cycle boundary.
    pub fn set_reveal(&mut self, on: bool) {
        self.rwm_request = on;
    }

    /// "Almost all land explored": no 16×16 square holds `min(80, 176 −
    /// 16·d)` or more land cells (grass-family ground, or not blocked)
    /// with displayed fog > 3 — and none at all once that limit is ≤ 0.
    /// d = 1 + the square's distance to the map border in squares;
    /// squares with d ≤ 2 always count as explored.
    pub fn almost_all_explored(&self, g: &Game) -> bool {
        let w = &g.world;
        let (across, down) = (self.w / 16, self.h / 16);
        for sy in 0..down {
            for sx in 0..across {
                let d = (sx + 1).min(sy + 1).min(across - sx).min(down - sy);
                if d <= 2 {
                    continue;
                }
                let limit = (176 - 16 * d).min(80);
                let mut dark = 0;
                for y in sy * 16..(sy + 1) * 16 {
                    for x in sx * 16..(sx + 1) * 16 {
                        let i = (y * self.w + x) as usize;
                        let land = crate::world::ground::grass_family(w.ground[i])
                            || w.flags[i] & crate::world::flag::BLOCKED == 0;
                        if land && self.shown[i] > 3 {
                            dark += 1;
                            if dark >= limit {
                                return false;
                            }
                        }
                    }
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::tests::world;

    /// The static layer by its rule, cell by cell.
    fn by_rule(w: &World, seen: &[bool; 256]) -> Vec<u8> {
        let ours: Vec<bool> = w.owner.iter().map(|o| seen[usize::from(*o)]).collect();
        let mut all: Vec<u8> = ours.iter().map(|o| if *o { 0 } else { 7 }).collect();
        for p in (0..w.cells()).filter(|i| ours[*i]).map(|i| w.pos(i)) {
            let beside: Vec<usize> = DIRS.iter().map(|&(dx, dy)| p.offset(dx, dy)).filter(|q| w.inside(*q)).map(|q| w.idx(q)).filter(|i| !ours[*i]).collect();
            beside.iter().for_each(|i| all[*i] = all[*i].min(1));
            let sp = Spiral::get();
            for e in sp.up_to(6).iter().filter(|e| !beside.is_empty() && e.ring >= 2) {
                let q = p.offset(e.dx.into(), e.dy.into());
                if w.inside(q) {
                    all[w.idx(q)] = all[w.idx(q)].min(e.ring);
                }
            }
        }
        all
    }

    /// Whatever changes on the land, the layer is as if it had been made anew.
    #[test]
    fn what_is_seen_follows_the_land() {
        let rows = ROWS as i32;
        for edge in [Edge::End, Edge::Wrap { shift: 20 }] {
            let mut w = world(40, 3 * rows - 10, edge);
            let mut seen = [false; 256];
            (seen[1], seen[3]) = (true, true);
            let (mut stat, mut made_from) = (Vec::new(), None);
            // land in the corner, over the border between two parts, near one, that of others, and lost again
            let blobs = [(Pos::new(0, 0), 5, 1), (Pos::new(20, rows - 1), 4, 1), (Pos::new(30, 2 * rows + 6), 0, 3), (Pos::new(22, rows), 3, 2), (Pos::new(39, 3 * rows - 11), 2, 1), (Pos::new(20, rows - 3), 2, 0)];
            for (at, radius, owner) in blobs {
                for i in 0..w.cells() {
                    if w.pos(i).dist(at) <= radius {
                        w.owner[i] = owner;
                    }
                }
                follow_land(&mut stat, &mut made_from, &w, seen);
                assert!(stat == by_rule(&w, &seen), "{edge:?} {at:?}");
            }
            // an alliance ends
            seen[3] = false;
            follow_land(&mut stat, &mut made_from, &w, seen);
            assert!(stat == by_rule(&w, &seen));
            assert!(stat.contains(&0) && stat.contains(&6) && stat.contains(&7));
        }
    }
}
