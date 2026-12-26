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
    /// Somebody else fills it: [`Fog::given`].
    #[serde(skip)]
    given: bool,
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
            given: false,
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

    /// Fog of another game's player, who sees by other rules: nothing at first, then what
    /// [`Fog::set`] says.
    pub fn given(g: &Game, player: u8) -> Fog {
        let none = || vec![7; g.world.cells()];
        Fog {
            player,
            allies_reveal: false,
            w: g.world.w,
            h: g.world.h,
            stat: Vec::new(),
            dynamic: Vec::new(),
            shown: none(),
            previous: none(),
            phase: 0,
            version: 0,
            rwm_request: false,
            rwm: false,
            rwm_cycles: 0,
            given: true,
        }
    }

    /// The match is at another time now: who sees what is as it is there, and what was seen stays
    /// known.
    pub fn renew(&mut self, g: &Game) {
        if self.given || self.rwm {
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

    /// Made by [`Fog::given`].
    pub fn is_given(&self) -> bool {
        self.given
    }

    pub fn set(&mut self, p: Pos, value: u8) {
        if p.x < 0 || p.y < 0 || p.x >= self.w || p.y >= self.h {
            return;
        }
        let i = (p.y * self.w + p.x) as usize;
        self.previous[i] = self.shown[i];
        if self.shown[i] != value {
            self.shown[i] = value;
            self.version += 1;
        }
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
        let n = self.w;
        let w = &g.world;
        let mut s = vec![7u8; w.cells()];
        let mut border = Vec::new();
        for i in 0..w.cells() {
            if self.sees_for_us(g, w.owner[i]) {
                s[i] = 0;
            }
        }
        for y in 0..self.h {
            for x in 0..n {
                let i = (y * n + x) as usize;
                if s[i] != 0 {
                    continue;
                }
                let p = Pos::new(x, y);
                let mut edge = false;
                for &(dx, dy) in &DIRS {
                    let q = p.offset(dx, dy);
                    if w.inside(q) {
                        let j = w.idx(q);
                        if s[j] != 0 {
                            s[j] = s[j].min(1);
                            edge = true;
                        }
                    }
                }
                if edge {
                    border.push(p);
                }
            }
        }
        let sp = Spiral::get();
        for p in border {
            for e in &sp.entries[sp.first(2)..=sp.last(6)] {
                let q = p.offset(e.dx as i32, e.dy as i32);
                if w.inside(q) {
                    let j = w.idx(q);
                    s[j] = s[j].min(e.ring);
                }
            }
        }
        self.stat = s;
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
        if slice == 0 {
            for &(p, owner, until) in &g.mil.fog_spots {
                if until > g.tick && self.sees_for_us(g, owner) {
                    spots.push((p, 35));
                }
            }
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

    /// One tick of the 40-tick fog cycle: 32 reveal slices, then 8 display bands.
    pub fn update(&mut self, g: &Game) {
        if self.given {
            return;
        }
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
            for y in y0..y1 {
                for x in 0..self.w {
                    let i = (y * self.w + x) as usize;
                    let prev = self.shown[i];
                    let d = self.dynamic[i];
                    let new = if prev < 7 { d.min(prev.max(3)) } else { d };
                    self.previous[i] = prev;
                    if new != prev {
                        self.shown[i] = new;
                        self.version += 1;
                    }
                }
            }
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
