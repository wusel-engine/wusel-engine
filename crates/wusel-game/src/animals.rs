//! Wild animals and hunting (`Animals.cfg`).
//!
//! A small, deterministic model of the original's behaviour. Animals are
//! not entities: they live in [`Animals`] (one field of `Game`), do not occupy
//! `map_obj` (settlers walk through them) and draw from the animal manager's
//! own generator (seed 688265585), so they do not shift the game RNG.

use crate::entity::{Activity, Id, JobRun, Kind};
use crate::game::Game;
use crate::grid::{DIRS, Pos, Spiral};
use crate::production::Next;
use crate::rng::Rand16;
use crate::world::{flag, ground};
use serde::{Deserialize, Serialize};

/// Settler type of the hunter.
pub const HUNTER: u16 = 11;
/// Search type `SEARCH_VENISON`.
pub const SEARCH_VENISON: i32 = 16;

/// Ticks per step, wandering and fleeing alike (land animals 10 ticks
/// per cell, fixed).
const WALK_TICKS: u8 = 10;
const FLEE_TICKS: u8 = 10;
/// A runaway animal flees from settlers within this distance.
const FLEE_DIST: usize = 3;
/// Wandering animals stay within this distance of their home cell.
const HOME_RANGE: i32 = 10;
/// A carcass that nobody collects disappears after this many ticks.
const CARCASS_TICKS: u32 = 2000;
/// Square size of the population pass (AI resource map squares).
const SQUARE: i32 = 16;

/// Animal habitats (`ANIMAL_LAND_*`).
pub mod land {
    pub const GRASS: i32 = 1;
    pub const PLAIN: i32 = 2;
    pub const LIGHTFOREST: i32 = 3;
    pub const DEEPFOREST: i32 = 4;
    pub const DARK: i32 = 8;
}

/// Animal gfx jobs (set 8) per species: (walk, idle, die). Species
/// without an own idle/die job reuse walk.
pub const JOBS: [(u16, u16, u16); 18] = [
    (0, 0, 0),
    (2, 1, 3),    // boar
    (5, 4, 5),    // dark bug
    (7, 6, 7),    // big dark bug
    (9, 8, 11),   // deer (female)
    (13, 12, 15), // deer (male)
    (17, 16, 17), // fox
    (19, 18, 19), // chicken
    (21, 20, 21), // jaguar
    (23, 22, 24), // rabbit
    (25, 25, 25), // dolphin
    (26, 26, 26), // nessy
    (28, 28, 28), // shark
    (29, 30, 33), // wild bear
    (34, 35, 34), // wolf
    (36, 36, 36), // fish
    (38, 37, 39), // rabbit 2
    (40, 41, 40), // bull
];

/// Per-species data from `Animals.cfg`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Species {
    pub land: i32,
    pub huntable: bool,
    pub runaway: bool,
    /// ≥ 0: mystic animal of that tribe.
    pub race: i32,
}

/// What an animal is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AState {
    /// Standing (idle animation).
    Idle,
    /// Walking `left` more steps in direction `dir`.
    Walk { dir: u8, left: u8 },
    /// Running away from a settler, `left` more steps.
    Flee { left: u8 },
    /// Shot: a carcass until collected or `until`.
    Dead { until: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Animal {
    pub uid: u32,
    /// Species 1..17 (`ANIMAL_*`).
    pub species: u8,
    pub pos: Pos,
    /// Previous cell, start tick and length of the current step (rendering).
    pub from: Pos,
    pub step_start: u32,
    pub step_ticks: u8,
    pub dir: u8,
    /// Current gfx job (set 8) and its start tick.
    pub anim: u16,
    pub anim_start: u32,
    pub home: Pos,
    pub state: AState,
    /// Hunter that reserved this animal (0 = none), with his unique id.
    pub hunter: Id,
    pub hunter_uid: u32,
    /// Next update tick.
    pub next: u32,
}

/// All animals of a game.
#[derive(Clone, Serialize, Deserialize)]
pub struct Animals {
    /// The animal manager's generator.
    pub rng: Rand16,
    /// Animal slots; `None` = free.
    pub list: Vec<Option<Animal>>,
    pub next_uid: u32,
    /// Population pass done.
    pub populated: bool,
    /// Cell → slot + 1 (derived, rebuilt after loading).
    #[serde(skip)]
    at: Vec<u16>,
}

impl Default for Animals {
    fn default() -> Self {
        Animals {
            rng: Rand16::new(Rand16::AMBIENT_SEED),
            list: Vec::new(),
            next_uid: 1,
            populated: false,
            at: Vec::new(),
        }
    }
}

impl Animals {
    /// Live animals (and carcasses) with their slot index.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &Animal)> {
        self.list
            .iter()
            .enumerate()
            .filter_map(|(i, a)| a.as_ref().map(|a| (i, a)))
    }

    pub fn count(&self) -> usize {
        self.iter()
            .filter(|(_, a)| !matches!(a.state, AState::Dead { .. }))
            .count()
    }

    pub fn get(&self, i: usize) -> Option<&Animal> {
        self.list.get(i)?.as_ref()
    }
}

impl Game {
    /// `Animals.cfg` data of a species.
    pub fn species(&self, s: u8) -> Species {
        let Some(name) = wusel_formats::defines::name(wusel_formats::defines::ANIMAL_TYPES, s as i32)
        else {
            return Species::default();
        };
        let r = self.rules();
        let c = &r.config;
        Species {
            land: c.int(name, "LAND_TYPE", 0),
            huntable: c.int(name, "HUNTABLE", 0) == 1,
            runaway: c.int(name, "RUNAWAY", 0) == 1,
            race: c.int(name, "RACE", -1),
        }
    }

    fn animal_data(&self, key: &str, default: i32) -> i32 {
        self.rules().config.int("ANIMAL_DATA", key, default)
    }

    fn ensure_animal_index(&mut self) {
        if self.animals.at.len() != self.world.cells() {
            self.rebuild_animal_index();
        }
    }

    /// Rebuild the cell → animal index (derived; after loading).
    pub fn rebuild_animal_index(&mut self) {
        let n = self.world.cells();
        let mut at = vec![0u16; n];
        for (i, a) in self.animals.iter() {
            if self.world.inside(a.pos) {
                at[self.world.idx(a.pos)] = i as u16 + 1;
            }
        }
        self.animals.at = at;
    }

    /// Slot of the animal on cell `p`.
    pub fn animal_at(&self, p: Pos) -> Option<usize> {
        if !self.world.inside(p) {
            return None;
        }
        match self.animals.at.get(self.world.idx(p)) {
            Some(&v) if v > 0 => Some(v as usize - 1),
            _ => None,
        }
    }

    /// A land animal may stand on `c`.
    fn animal_cell_ok(&self, c: Pos, dark: bool) -> bool {
        if !self.world.inside(c) {
            return false;
        }
        let i = self.world.idx(c);
        let w = &self.world;
        w.flags[i] & (flag::BLOCKED | flag::BUILDING | flag::REPELLING) == 0
            && w.map_obj[i] == 0
            && w.pile[i] == 0
            && ground::props(w.ground[i]) & ground::LAND != 0
            && (w.flags[i] & flag::DARK != 0) == dark
            && self.animals.at.get(i).is_none_or(|&v| v == 0)
    }

    /// Put a new animal on the map.
    pub fn add_animal(&mut self, species: u8, pos: Pos) -> Option<usize> {
        self.ensure_animal_index();
        let max = self.animal_data("MAX_ANIMALS", 1000).clamp(0, 65000) as usize;
        if self.animals.count() >= max {
            return None;
        }
        let dark = self.species(species).land == land::DARK;
        if !self.animal_cell_ok(pos, dark) {
            return None;
        }
        let tick = self.tick;
        let uid = self.animals.next_uid;
        self.animals.next_uid += 1;
        let next = tick + 1 + self.animals.rng.modulo(60);
        let a = Animal {
            uid,
            species,
            pos,
            from: pos,
            step_start: tick,
            step_ticks: 0,
            dir: self.animals.rng.modulo(6) as u8,
            anim: JOBS[species as usize % 18].1,
            anim_start: tick,
            home: pos,
            state: AState::Idle,
            hunter: 0,
            hunter_uid: 0,
            next,
        };
        let slot = match self.animals.list.iter().position(Option::is_none) {
            Some(s) => {
                self.animals.list[s] = Some(a);
                s
            }
            None => {
                self.animals.list.push(Some(a));
                self.animals.list.len() - 1
            }
        };
        let i = self.world.idx(pos);
        self.animals.at[i] = slot as u16 + 1;
        Some(slot)
    }

    fn remove_animal(&mut self, slot: usize) {
        let Some(a) = self.animals.list.get_mut(slot).and_then(Option::take) else {
            return;
        };
        if self.world.inside(a.pos) {
            let i = self.world.idx(a.pos);
            if self.animals.at.get(i) == Some(&(slot as u16 + 1)) {
                self.animals.at[i] = 0;
            }
        }
    }

    /// Initial population: per 16×16 square of mostly land, with chance
    /// `LAND_POP` %, one animal of a species whose habitat matches the
    /// square (classified by its tree count); huntable with chance
    /// `HUNT_PERCENT` %. Mystic animals only for tribes in the game, at most
    /// `MAX_MYSTIC` of each.
    pub fn populate_animals(&mut self) {
        self.animals.populated = true;
        self.ensure_animal_index();
        let pop = self.animal_data("LAND_POP", 8).clamp(0, 100) as u32;
        let hunt = self.animal_data("HUNT_PERCENT", 50).clamp(0, 100) as u32;
        let plain = self.animal_data("PLAIN_TREES", 1);
        let light = self.animal_data("LIGHT_TREES", 4);
        let deep = self.animal_data("DEEP_TREES", 8);
        let max_mystic = self.animal_data("MAX_MYSTIC", 4).max(0) as usize;
        let species: Vec<(u8, Species)> = (1..18u8).map(|s| (s, self.species(s))).collect();
        let tribes: Vec<u8> = self.players.iter().map(|p| p.tribe).collect();
        let mut mystic = [0usize; 18];
        let (w, h) = (self.world.w, self.world.h);
        let (across, down) = self.world.squares(SQUARE);
        for sy in 0..down {
            for sx in 0..across {
                let (x0, y0) = (sx * SQUARE, sy * SQUARE);
                let (mut land_cells, mut trees, mut dark) = (0, 0, 0);
                for y in y0..(y0 + SQUARE).min(h) {
                    for x in x0..(x0 + SQUARE).min(w) {
                        let i = self.world.idx(Pos::new(x, y));
                        if ground::props(self.world.ground[i]) & ground::LAND != 0
                            && self.world.flags[i] & flag::BLOCKED == 0
                        {
                            land_cells += 1;
                        }
                        if crate::nature::is_tree(self.world.deco[i]) {
                            trees += 1;
                        }
                        if self.world.flags[i] & flag::DARK != 0 {
                            dark += 1;
                        }
                    }
                }
                if land_cells < SQUARE * SQUARE / 2 {
                    continue;
                }
                let habitat = if dark * 2 > land_cells {
                    land::DARK
                } else if trees >= deep {
                    land::DEEPFOREST
                } else if trees >= light {
                    land::LIGHTFOREST
                } else if trees >= plain {
                    land::PLAIN
                } else {
                    land::GRASS
                };
                if !self.animals.rng.percent(pop) {
                    continue;
                }
                let fits: Vec<(u8, Species)> = species
                    .iter()
                    .copied()
                    .filter(|(s, sp)| {
                        sp.land == habitat
                            && (sp.race < 0
                                || (tribes.contains(&(sp.race as u8))
                                    && mystic[*s as usize] < max_mystic))
                    })
                    .collect();
                if fits.is_empty() {
                    continue;
                }
                let (h, o): (Vec<_>, Vec<_>) = fits.iter().partition(|f| f.1.huntable);
                let group = if h.is_empty() {
                    o
                } else if o.is_empty() || self.animals.rng.percent(hunt) {
                    h
                } else {
                    o
                };
                let (s, sp) = group[self.animals.rng.modulo(group.len() as u32) as usize];
                for _ in 0..16 {
                    let x = x0 + self.animals.rng.modulo(SQUARE as u32) as i32;
                    let y = y0 + self.animals.rng.modulo(SQUARE as u32) as i32;
                    if self.add_animal(s, Pos::new(x, y)).is_some() {
                        if sp.race >= 0 {
                            mystic[s as usize] += 1;
                        }
                        break;
                    }
                }
            }
        }
    }

    /// Animal update, once per tick after the script update.
    pub fn animals_tick(&mut self) {
        if !self.animals.populated {
            self.populate_animals();
        }
        self.ensure_animal_index();
        let tick = self.tick;
        for slot in 0..self.animals.list.len() {
            let due = self.animals.get(slot).is_some_and(|a| a.next <= tick);
            if due {
                self.update_animal(slot);
            }
        }
    }

    fn set_animal_anim(&mut self, slot: usize, job: u16) {
        let tick = self.tick;
        if let Some(a) = self.animals.list[slot].as_mut() {
            if a.anim != job {
                a.anim = job;
                a.anim_start = tick;
            }
        }
    }

    fn update_animal(&mut self, slot: usize) {
        let tick = self.tick;
        let a = self.animals.list[slot].clone().unwrap();
        let jobs = JOBS[a.species as usize % 18];
        if let AState::Dead { until } = a.state {
            if tick >= until {
                self.remove_animal(slot);
            } else {
                self.animals.list[slot].as_mut().unwrap().next = until;
            }
            return;
        }
        // reserved by a hunter: stand still while he comes
        if a.hunter != 0 {
            if self.hunter_still_after(a.hunter, a.hunter_uid, a.pos) {
                self.set_animal_anim(slot, jobs.1);
                let an = self.animals.list[slot].as_mut().unwrap();
                an.state = AState::Idle;
                an.next = tick + 31;
                return;
            }
            let an = self.animals.list[slot].as_mut().unwrap();
            an.hunter = 0;
            an.hunter_uid = 0;
        }
        let sp = self.species(a.species);
        let dark = sp.land == land::DARK;
        // a building or object was put on the animal's cell: it runs off
        let i = self.world.idx(a.pos);
        if self.world.flags[i] & (flag::BLOCKED | flag::BUILDING) != 0 {
            let out = (0..6u8)
                .map(|d| (d, a.pos.step(d)))
                .find(|&(_, c)| self.animal_cell_ok(c, dark));
            match out {
                Some((d, c)) => self.animal_step(slot, d, c, FLEE_TICKS, jobs.0),
                None => self.remove_animal(slot),
            }
            return;
        }
        // runaway animals flee from settlers nearby
        if sp.runaway {
            if let Some(threat) = self.settler_near(a.pos, FLEE_DIST) {
                let left = match a.state {
                    AState::Flee { left } if left > 0 => left,
                    _ => 3,
                };
                let best = (0..6u8)
                    .map(|d| (d, a.pos.step(d)))
                    .filter(|&(_, c)| self.animal_cell_ok(c, dark))
                    .max_by_key(|&(d, c)| (c.dist(threat), std::cmp::Reverse(d)));
                if let Some((d, c)) = best {
                    self.animal_step(slot, d, c, FLEE_TICKS, jobs.0);
                    self.animals.list[slot].as_mut().unwrap().state =
                        AState::Flee { left: left - 1 };
                    return;
                }
            }
        }
        let state = match a.state {
            AState::Flee { .. } => AState::Idle,
            s => s,
        };
        match state {
            AState::Walk { dir, left } if left > 0 => {
                let c = a.pos.step(dir);
                if self.animal_cell_ok(c, dark) {
                    self.animal_step(slot, dir, c, WALK_TICKS, jobs.0);
                    self.animals.list[slot].as_mut().unwrap().state = AState::Walk {
                        dir,
                        left: left - 1,
                    };
                    return;
                }
                self.animal_idle(slot, jobs.1);
            }
            _ => {
                if self.animals.rng.modulo(100) < 40 {
                    let dir = if a.pos.dist(a.home) > HOME_RANGE {
                        crate::grid::direction_of(a.home.x - a.pos.x, a.home.y - a.pos.y)
                    } else {
                        self.animals.rng.modulo(6) as u8
                    };
                    let left = 1 + self.animals.rng.modulo(4) as u8;
                    let an = self.animals.list[slot].as_mut().unwrap();
                    an.state = AState::Walk { dir, left };
                    an.next = tick + 1;
                } else {
                    self.animal_idle(slot, jobs.1);
                }
            }
        }
    }

    fn animal_idle(&mut self, slot: usize, job: u16) {
        let wait = 20 + self.animals.rng.modulo(60);
        self.set_animal_anim(slot, job);
        let tick = self.tick;
        let an = self.animals.list[slot].as_mut().unwrap();
        an.state = AState::Idle;
        an.next = tick + wait;
    }

    fn animal_step(&mut self, slot: usize, dir: u8, to: Pos, ticks: u8, job: u16) {
        let tick = self.tick;
        self.set_animal_anim(slot, job);
        let from = self.animals.list[slot].as_ref().unwrap().pos;
        let (fi, ti) = (self.world.idx(from), self.world.idx(to));
        if self.animals.at[fi] == slot as u16 + 1 {
            self.animals.at[fi] = 0;
        }
        self.animals.at[ti] = slot as u16 + 1;
        let an = self.animals.list[slot].as_mut().unwrap();
        an.from = from;
        an.pos = to;
        an.dir = dir;
        an.step_start = tick;
        an.step_ticks = ticks;
        an.next = tick + ticks as u32;
    }

    /// Position of a visible settler within `r` cells of `p`.
    fn settler_near(&self, p: Pos, r: usize) -> Option<Pos> {
        Spiral::get().up_to(r).iter().skip(1).find_map(|e| {
            let c = p.offset(e.dx as i32, e.dy as i32);
            if !self.world.inside(c) {
                return None;
            }
            let o = self.world.map_obj[self.world.idx(c)];
            match self.entities.get(o).map(|e| &e.kind) {
                Some(Kind::Settler(s)) if s.visible && s.stype != crate::military::DOOR_TYPE => {
                    Some(c)
                }
                _ => None,
            }
        })
    }

    /// The hunter `h` is still on his way to (or shooting at) cell `p`.
    fn hunter_still_after(&self, h: Id, uid: u32, p: Pos) -> bool {
        let Some(e) = self.entities.get(h).filter(|e| e.alive && e.uid == uid) else {
            return false;
        };
        matches!(&e.kind, Kind::Settler(s)
            if matches!(&s.activity, Activity::Job(r) if r.target == Some(p)))
    }

    // ------------------------------------------------------------ hunter

    /// Hunter hut work check (search `VENISON`): the first free huntable
    /// animal in spiral order of the working area that stands in the hut's
    /// eco-sector is reserved and hunted.
    pub(crate) fn hunter_next(&mut self, b: Id, lists: &[i32]) -> Next {
        self.ensure_animal_index();
        let Some(&hunt) = lists.get(1) else {
            return Next::Wait(31);
        };
        let Some((owner, at)) = self.entities.get(b).map(|e| (e.owner, e.pos)) else {
            return Next::Wait(31);
        };
        let Some(bld) = self.entities.building(b).cloned() else {
            return Next::Wait(31);
        };
        let Some(info) = self.building_info(self.tribe_of(owner), bld.btype) else {
            return Next::Wait(31);
        };
        let center = at.offset(bld.work_center.0, bld.work_center.1);
        let radius = info
            .working_area_radius
            .clamp(1, crate::grid::SPIRAL_MAX_RING) as usize;
        let eco = self.entity_eco(b);
        let found = Spiral::get().up_to(radius).iter().find_map(|e| {
            let c = center.offset(e.dx as i32, e.dy as i32);
            let slot = self.animal_at(c)?;
            let a = self.animals.get(slot)?;
            (a.hunter == 0
                && !matches!(a.state, AState::Dead { .. })
                && self.species(a.species).huntable
                && self.eco_of(c) == eco)
                .then_some((slot, c))
        });
        let Some((slot, c)) = found else {
            return Next::Wait(31);
        };
        let worker = bld.worker;
        let wuid = self.entities.get(worker).map_or(0, |e| e.uid);
        let tick = self.tick;
        let a = self.animals.list[slot].as_mut().unwrap();
        a.hunter = worker;
        a.hunter_uid = wuid;
        a.state = AState::Idle;
        a.next = tick + 31;
        Next::Job(hunt, Some(c))
    }

    /// The hunter's shot (`WORK_ON_ENTITY` at the end of the hunt list):
    /// the animal reserved on `p` dies and becomes a carcass. `None` if no
    /// animal stands there.
    pub(crate) fn shoot_animal_at(&mut self, p: Pos) -> Option<bool> {
        self.ensure_animal_index();
        let slot = self.animal_at(p)?;
        let a = self.animals.get(slot)?;
        if a.hunter == 0 || matches!(a.state, AState::Dead { .. }) {
            return None;
        }
        let i = self.world.idx(p);
        if self.world.flags[i] & (flag::BLOCKED | flag::BUILDING) != 0 {
            return None;
        }
        let die = JOBS[a.species as usize % 18].2;
        let tick = self.tick;
        self.set_animal_anim(slot, die);
        let a = self.animals.list[slot].as_mut().unwrap();
        a.state = AState::Dead {
            until: tick + CARCASS_TICKS,
        };
        a.next = tick + CARCASS_TICKS;
        Some(true)
    }

    /// End of a hunter's job list: after the hunt list the harvest list
    /// (collect the meat) starts if the shot killed the animal. `None` for
    /// other settlers/lists; `Some(false)`: nothing to collect.
    pub(crate) fn hunt_finished(&mut self, id: Id, run: &JobRun) -> Option<bool> {
        self.ensure_animal_index();
        let (tribe, stype) = {
            let e = self.entities.get(id)?;
            match &e.kind {
                Kind::Settler(s) => (e.tribe, s.stype),
                _ => return None,
            }
        };
        if stype != HUNTER {
            return None;
        }
        let lists = self.settler_values(tribe, stype)?.anim_lists.clone();
        if lists.get(1) != Some(&run.list) {
            return None;
        }
        let harvest = *lists.get(2)?;
        let Some(t) = run.target else {
            return Some(false);
        };
        let dead = self
            .animal_at(t)
            .and_then(|s| self.animals.get(s))
            .is_some_and(|a| matches!(a.state, AState::Dead { .. }));
        if !dead {
            return Some(false);
        }
        if run.reserved && self.world.inside(t) {
            let i = self.world.idx(t);
            self.world.flags[i] &= !flag::WORK;
        }
        let mut next = JobRun::new(harvest, run.building, t);
        next.target = Some(t);
        if let Some(s) = self.entities.settler_mut(id) {
            s.activity = Activity::Job(next);
        }
        self.sched.register(id, 1);
        Some(true)
    }

    /// `RESOURCE_GATHERING` on a carcass: the hunter takes the meat.
    pub(crate) fn take_carcass(&mut self, p: Pos) -> bool {
        self.ensure_animal_index();
        let Some(slot) = self.animal_at(p) else {
            return false;
        };
        if !self
            .animals
            .get(slot)
            .is_some_and(|a| matches!(a.state, AState::Dead { .. }))
        {
            return false;
        }
        self.remove_animal(slot);
        true
    }

    /// Viking food spell: deer on open grass around `at`, as near as nobody is within two cells
    /// of them. Returns how many came.
    pub fn spawn_game(&mut self, at: Pos, r: i32, n: usize) -> usize {
        const DEER: u8 = 5;
        self.ensure_animal_index();
        let mut made = 0;
        for e in Spiral::get().up_to(r.clamp(0, 30) as usize) {
            if made >= n {
                break;
            }
            let c = at.offset(e.dx as i32, e.dy as i32);
            if !self.world.inside(c) {
                continue;
            }
            let i = self.world.idx(c);
            let w = &self.world;
            if w.ground[i] >> 4 != 1 || w.flags[i] & flag::BLOCKED != 0 || w.map_obj[i] != 0 || w.deco[i] != 0 {
                continue;
            }
            let alone = Spiral::get().up_to(2)[1..].iter().all(|e| {
                let q = c.offset(e.dx as i32, e.dy as i32);
                !w.inside(q) || (w.map_obj[w.idx(q)] == 0 && self.animals.at[w.idx(q)] == 0)
            });
            if alone && self.add_animal(DEER, c).is_some() {
                made += 1;
            }
        }
        made
    }

    /// Fish migration of the world-time cursor (step 2): one unit moves from
    /// a fish cell to a neighbouring water cell that already holds fish. The
    /// neighbour is chosen without a random draw (open question 1):
    /// direction `(cell + tick) mod 6`.
    pub(crate) fn migrate_fish(&mut self, i: usize) {
        let r = self.world.resource[i];
        if r >> 4 != 0 || r & 15 == 0 {
            return;
        }
        let p = self.world.pos(i);
        let d = ((i as u32).wrapping_add(self.tick) % 6) as usize;
        let c = p.offset(DIRS[d].0, DIRS[d].1);
        if !self.world.inside(c) {
            return;
        }
        let j = self.world.idx(c);
        let q = self.world.resource[j];
        let fam = self.world.ground[j] >> 4;
        if (fam == 0 || fam == 6) && q >> 4 == 0 && q & 15 > 0 && q & 15 < 15 {
            self.world.resource[i] = r - 1;
            self.world.resource[j] = q + 1;
        }
    }
}
