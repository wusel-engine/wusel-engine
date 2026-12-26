//! Wild animals and hunting (`Animals.cfg`).
//!
//! They come all game long: in every square of 16×16 cells without one an animal appears
//! after a while, if its trees suit some species. So thin woods feed hunters for ever.
//! Animals are not entities: they live in [`Animals`] (one field of `Game`), do not occupy
//! `map_obj` (settlers walk through them) and draw from the animal manager's
//! own generator (seed 688265585), so they do not shift the game RNG.

use crate::entity::{Activity, Id, JobRun, Kind};
use crate::game::Game;
use crate::grid::{DIRS, Pos, Spiral};
use crate::production::Next;
use crate::rng::Rand16;
use crate::world::{flag, ground};
use serde::{Deserialize, Serialize};
use wusel_threads::pieces::Pieces;

/// A hunter who has looked so often without seeing an animal, for two minutes, says so.
const NO_ANIMALS: u32 = 2 * 60 * crate::game::TICKS_PER_SECOND / 31;

/// Settler type of the hunter.
pub const HUNTER: u16 = 11;
/// Search type `SEARCH_VENISON`.
pub const SEARCH_VENISON: i32 = 16;

const RABBIT: u8 = 9;
const RABBIT_2: u8 = 16;
/// Kind of a cell's resource: a grown tree.
const TREE: u8 = 7;

/// Ticks per step, wandering and fleeing alike (land animals 10 ticks
/// per cell, fixed).
const STEP_TICKS: u8 = 10;
/// Steps for which a fleeing animal keeps its direction.
const FLEE_STEPS: u8 = 5;
/// A carcass that nobody collects disappears after this many ticks.
const CARCASS_TICKS: u32 = 450;
/// The hunter shoots from less than this many cells away.
const SHOT: i32 = 12;
/// So many cells of a square have to be of a habitat's ground for an animal to come,
/// and more of them for it to stay there.
const GROUND: i32 = 100;
const GROUND_TO_STAY: i32 = 120;
/// Trees in the forests' squares end here.
const MANY_TREES: i32 = 255;
/// Side of a square: one animal lives in each (AI resource map squares).
const SQUARE: i32 = 16;

/// Animal habitats (`ANIMAL_LAND_*`).
pub mod land {
    pub const GRASS: i32 = 1;
    pub const PLAIN: i32 = 2;
    pub const LIGHTFOREST: i32 = 3;
    pub const DEEPFOREST: i32 = 4;
    pub const DARK: i32 = 8;
    pub const TOWN: i32 = 9;
}

/// Frames of the idle animation per species: so long they graze.
const IDLE_TICKS: [u32; 18] = [1, 14, 9, 9, 14, 14, 12, 8, 14, 12, 1, 1, 1, 14, 14, 1, 12, 14];

/// What a square of the map offers animals.
struct Square {
    dark: i32,
    grass: i32,
    trees: i32,
    town: bool,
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
    /// (Animals used to be placed once, at the first tick; now they come all game long.)
    pub populated: bool,
    /// Cell → slot + 1 (derived, rebuilt after loading).
    #[serde(skip)]
    at: Pieces<u16, 256>,
}

impl Default for Animals {
    fn default() -> Self {
        Animals {
            rng: Rand16::new(Rand16::AMBIENT_SEED),
            list: Vec::new(),
            next_uid: 1,
            populated: false,
            at: Pieces::default(),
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
        let mut at = Pieces::of(0u16, n);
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

    /// Free for an animal: nothing and nobody on it.
    fn animal_cell_free(&self, c: Pos) -> bool {
        if !self.world.inside(c) {
            return false;
        }
        let i = self.world.idx(c);
        let w = &self.world;
        w.flags[i] & (flag::BLOCKED | flag::BUILDING) == 0
            && w.map_obj[i] == 0
            && w.pile[i] == 0
            && w.deco[i] == 0
            && self.animals.at.get(i).is_none_or(|&v| v == 0)
    }

    /// Ground on which animals of a habitat live.
    fn animal_ground(&self, c: Pos, land: i32) -> bool {
        if !self.world.inside(c) {
            return false;
        }
        let i = self.world.idx(c);
        let dark = self.world.flags[i] & flag::DARK != 0;
        match land {
            land::DARK => dark,
            land::TOWN => !dark && ground::props(self.world.ground[i]) & ground::LAND != 0,
            _ => !dark && self.world.ground[i] >> 4 == 1,
        }
    }

    /// Put a new animal on the map.
    pub fn add_animal(&mut self, species: u8, pos: Pos) -> Option<usize> {
        self.ensure_animal_index();
        let max = self.animal_data("MAX_ANIMALS", 1000).clamp(0, 65000) as usize;
        if self.animals.count() >= max {
            return None;
        }
        if !self.animal_cell_free(pos) || !self.animal_ground(pos, self.species(species).land) {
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

    /// Cells of a square of the map.
    fn square_cells(&self, sx: i32, sy: i32) -> impl Iterator<Item = Pos> + use<> {
        let (w, h) = (self.world.w, self.world.h);
        let (x0, y0) = (sx * SQUARE, sy * SQUARE);
        let row = move |y| (x0.max(0)..(x0 + SQUARE).min(w)).map(move |x| Pos::new(x, y));
        (y0.max(0)..(y0 + SQUARE).min(h)).flat_map(row)
    }

    fn animal_square(&self, sx: i32, sy: i32) -> Square {
        let mut s = Square { dark: 0, grass: 0, trees: 0, town: false };
        for c in self.square_cells(sx, sy) {
            let i = self.world.idx(c);
            if self.world.flags[i] & flag::DARK != 0 {
                s.dark += 1;
            } else if self.world.ground[i] >> 4 == 1 {
                s.grass += 1;
            }
            s.trees += (self.world.resource[i] >> 4 == TREE) as i32;
            s.town |= self.building_on(c).is_some();
        }
        s
    }

    /// The building whose place is `c`.
    fn building_on(&self, c: Pos) -> Option<Pos> {
        let id = self.world.map_obj[self.world.idx(c)];
        (id != 0 && self.entities.building(id).is_some()).then_some(c)
    }

    /// Share of the land in the map, in percent (of every fourth row and column).
    fn land_share(&self) -> usize {
        let w = &self.world;
        let of = |y: i32| (0..w.w).step_by(4).map(move |x| Pos::new(x, y));
        let (mut land, mut all) = (0, 0);
        for c in (0..w.h).step_by(4).flat_map(of) {
            all += 1;
            land += !ground::is_water(w.ground[w.idx(c)]) as usize;
        }
        (100 * land / all.max(1)).max(1)
    }

    /// Animals come all game long: every tick one square of the map is drawn, and if none
    /// lives there, one may appear, as the trees suit it (none on a meadow without trees).
    /// So what hunters shoot comes back.
    fn animals_appear(&mut self) {
        let (across, down) = self.world.squares(SQUARE);
        let sx = self.animals.rng.modulo(across as u32) as i32;
        let sy = self.animals.rng.modulo(down as u32) as i32;
        let pop = self.animal_data("LAND_POP", 8).clamp(0, 100) as usize;
        let (left, top) = (sx * SQUARE, sy * SQUARE);
        let here = |a: &Animal| (left..left + SQUARE).contains(&a.pos.x) && (top..top + SQUARE).contains(&a.pos.y);
        if 100 * self.animals.iter().filter(|(_, a)| here(a)).count() > pop {
            return;
        }
        let square = self.animal_square(sx, sy);
        let habitat = if square.town {
            land::TOWN
        } else if square.dark > GROUND {
            land::DARK
        } else if square.grass <= GROUND || square.trees < self.animal_data("PLAIN_TREES", 1) {
            return;
        } else if square.trees < self.animal_data("LIGHT_TREES", 4) {
            land::PLAIN
        } else if square.trees < self.animal_data("DEEP_TREES", 8) {
            land::LIGHTFOREST
        } else {
            land::DEEPFOREST
        };
        let species: Vec<Species> = (0..18).map(|s| self.species(s)).collect();
        let fits: Vec<u8> = (1..18u8)
            .filter(|&s| {
                let sp = species[s as usize];
                sp.land == habitat && (sp.race < 0 || self.players.iter().any(|p| p.tribe as i32 == sp.race))
            })
            .collect();
        if fits.is_empty() {
            return;
        }
        let mut kind = fits[self.animals.rng.modulo(fits.len() as u32) as usize];
        if kind == RABBIT && self.animals.rng.modulo(10) < 5 {
            kind = RABBIT_2;
        }
        let max = self.animal_data("MAX_ANIMALS", 1000).max(0) as usize;
        let there = self.animals.iter().count();
        // (the land is only counted if it matters)
        if there >= max {
            return;
        }
        let limit = (pop * self.land_share() * (across * down) as usize / 10_000).min(max);
        if there >= limit {
            return;
        }
        let sp = species[kind as usize];
        if !sp.huntable {
            let hunt = self.animal_data("HUNT_PERCENT", 50).clamp(0, 100) as usize;
            let others = self.animals.iter().filter(|(_, a)| !species[a.species as usize % 18].huntable).count();
            let same = self.animals.iter().filter(|(_, a)| a.species == kind).count();
            let tribes = self.animal_data("MAX_MYSTIC", 4).max(0) as usize;
            if others >= (100 - hunt) * limit / 100 || (sp.race >= 0 && same >= tribes) {
                return;
            }
        }
        let at = match habitat {
            land::TOWN => self.between_houses(sx, sy),
            land::DARK => self.square_cells(sx, sy).find(|&c| {
                let inner = |v: i32| (1..SQUARE - 1).contains(&(v % SQUARE));
                inner(c.x) && inner(c.y) && self.animal_ground(c, land::DARK) && self.animal_cell_free(c)
            }),
            _ => self.behind_a_tree(sx, sy),
        };
        if let Some(at) = at {
            self.add_animal(kind, at);
        }
    }

    /// Behind the first grown tree from a random cell of a square on that hides a free one.
    fn behind_a_tree(&mut self, sx: i32, sy: i32) -> Option<Pos> {
        let mut x = self.animals.rng.modulo(SQUARE as u32) as i32;
        let mut y = self.animals.rng.modulo(SQUARE as u32) as i32;
        for _ in 2..SQUARE {
            y = if y < SQUARE { y.max(2) } else { 2 };
            for _ in 1..SQUARE {
                x = if x < SQUARE { x.max(1) } else { 1 };
                let tree = Pos::new(sx * SQUARE + x, sy * SQUARE + y);
                let behind = tree.offset(-1, -2);
                if self.world.inside(tree)
                    && self.world.resource[self.world.idx(tree)] >> 4 == TREE
                    && self.animal_cell_free(behind)
                {
                    return Some(behind);
                }
                x += 1;
            }
            y += 1;
        }
        None
    }

    fn houses(&self, sx: i32, sy: i32) -> impl Iterator<Item = Pos> + '_ {
        self.square_cells(sx, sy).filter_map(|c| self.building_on(c))
    }

    /// The middle between a house of a square and the next one, if there are houses all
    /// around: chickens.
    fn between_houses(&self, sx: i32, sy: i32) -> Option<Pos> {
        let around = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)));
        if around.filter(|&(dx, dy)| self.houses(sx + dx, sy + dy).next().is_some()).count() < 3 {
            return None;
        }
        let first = self.houses(sx, sy).next()?;
        let beside = || DIRS.iter().find_map(|d| self.houses(sx + d.0, sy + d.1).next());
        let next = self.houses(sx, sy).nth(1).or_else(beside)?;
        let c = Pos::new(first.x + (next.x - first.x) / 2, first.y + (next.y - first.y) / 2);
        let grass = self.animal_ground(c, land::GRASS);
        (grass && self.animal_cell_free(c)).then_some(c)
    }

    /// Animal update, once per tick after the script update.
    pub fn animals_tick(&mut self) {
        self.ensure_animal_index();
        self.animals.populated = true;
        self.animals_appear();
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
        // its land has turned dark, or is dark no longer
        if (sp.land == land::DARK) != self.world.flag(a.pos, flag::DARK) {
            self.remove_animal(slot);
            return;
        }
        // Somebody armed is near (the original looks at every second update only).
        let fleeing = matches!(a.state, AState::Flee { .. });
        if sp.runaway && (fleeing || self.animals.rng.modulo(2) == 0) {
            if let Some(threat) = self.armed_near(a.pos, self.animal_data("SEARCH_RAD", 10).clamp(1, 30) as usize) {
                let (want, left) = match a.state {
                    AState::Flee { left } if left > 0 => (a.dir, left),
                    _ => (self.way_from(a.pos, threat), FLEE_STEPS),
                };
                if let Some(d) = self.animal_way(slot, want, sp.land) {
                    self.animal_step(slot, d, a.pos.step(d), STEP_TICKS, jobs.0);
                    self.animals.list[slot].as_mut().unwrap().state = AState::Flee { left: left - 1 };
                    return;
                }
            }
        }
        let lost = !self.animal_ground(a.pos, sp.land);
        match self.animals.rng.modulo(100) {
            0..30 if !lost => self.animal_idle(slot, jobs.1),
            30..70 if !lost => self.animal_stand(slot, jobs.0, 10),
            _ => {
                // now and then it looks whether it still belongs here
                let want = match self.animals.rng.modulo(9) {
                    0 => self.way_home(slot, sp.land),
                    _ => None,
                };
                if let Some(d) = self.animal_way(slot, want.unwrap_or(a.dir), sp.land) {
                    self.animal_step(slot, d, a.pos.step(d), STEP_TICKS, jobs.0);
                    self.animals.list[slot].as_mut().unwrap().state = AState::Walk { dir: d, left: 0 };
                } else if self.animals.rng.modulo(45) == 0 {
                    // nowhere to go for long
                    self.remove_animal(slot);
                } else {
                    self.animal_stand(slot, jobs.0, 5);
                }
            }
        }
    }

    /// It grazes for one round of its animation.
    fn animal_idle(&mut self, slot: usize, job: u16) {
        self.set_animal_anim(slot, job);
        let tick = self.tick;
        let an = self.animals.list[slot].as_mut().unwrap();
        an.anim_start = tick;
        an.state = AState::Idle;
        an.next = tick + IDLE_TICKS[an.species as usize % 18].max(1);
    }

    /// It stands there for `ticks` and a bit.
    fn animal_stand(&mut self, slot: usize, job: u16, ticks: u32) {
        let more = if ticks > 5 { self.animals.rng.modulo(4) } else { 0 };
        self.set_animal_anim(slot, job);
        let tick = self.tick;
        let an = self.animals.list[slot].as_mut().unwrap();
        an.state = AState::Walk { dir: an.dir, left: 0 };
        an.next = tick + ticks + more;
    }

    /// Where an animal goes that wants to go to `want`: seven times out of ten there, if the
    /// ground is easy, else half left, half right or there; if it cannot, back or anywhere.
    /// Never beside anybody.
    fn animal_way(&mut self, slot: usize, want: u8, land: i32) -> Option<u8> {
        let at = self.animals.get(slot)?.pos;
        let straight = self.animals.rng.modulo(100) < 70;
        let alone = |c: Pos| {
            (0..6u8).map(|d| c.step(d)).all(|n| {
                n == at || !self.world.inside(n) || {
                    let i = self.world.idx(n);
                    self.world.map_obj[i] == 0 && self.animals.at[i] == 0
                }
            })
        };
        let good = |d: u8| {
            let c = at.step(d);
            self.animal_cell_free(c) && self.animal_ground(c, land)
        };
        let turned = |by: u8| (want + by) % 6;
        let ahead = good(want) && alone(at.step(want));
        if ahead && straight && !self.world.flag(at.step(want), flag::REPELLING) {
            return Some(want);
        }
        let mut ways: Vec<u8> = [5, 0, 1]
            .into_iter()
            .map(turned)
            .filter(|&d| good(d) && alone(at.step(d)) && (d != want || straight))
            .collect();
        if ways.is_empty() {
            ways = [2, 3, 4].into_iter().map(turned).filter(|&d| good(d)).collect();
        }
        if ways.is_empty() {
            ways = (0..6).filter(|&d| self.animal_cell_free(at.step(d))).collect();
        }
        let way = if straight && ways.contains(&want) {
            want
        } else {
            *ways.get(self.animals.rng.modulo(ways.len().max(1) as u32) as usize)?
        };
        let alone = (0..6u8).map(|d| at.step(way).step(d)).all(|n| {
            n == at || !self.world.inside(n) || self.world.map_obj[self.world.idx(n)] == 0
        });
        alone.then_some(way)
    }

    /// Away from `threat`, or one beside that, whichever is free.
    fn way_from(&mut self, at: Pos, threat: Pos) -> u8 {
        let away = (crate::grid::direction_of(threat.x - at.x, threat.y - at.y) + 3) % 6;
        let free: Vec<u8> = [0, 5, 1]
            .into_iter()
            .map(|by| (away + by) % 6)
            .filter(|&d| self.animal_cell_free(at.step(d)))
            .collect();
        match free.len() {
            0 => away,
            n => free[self.animals.rng.modulo(n as u32) as usize],
        }
    }

    /// Does the square of the animal still suit it? Then this is its home now; else the way
    /// to one beside it that does, or to where it was at home.
    fn way_home(&mut self, slot: usize, land: i32) -> Option<u8> {
        let a = self.animals.get(slot)?;
        let (at, home) = (a.pos, a.home);
        let (sx, sy) = (at.x / SQUARE, at.y / SQUARE);
        if self.suits(sx, sy, land) {
            self.animals.list[slot].as_mut()?.home = at;
            return None;
        }
        let ways: Vec<u8> =
            (0..6).filter(|&d| self.suits(sx + DIRS[d as usize].0, sy + DIRS[d as usize].1, land)).collect();
        match ways.len() {
            0 if home == at => None,
            0 => Some(crate::grid::direction_of(home.x - at.x, home.y - at.y)),
            n => Some(ways[self.animals.rng.modulo(n as u32) as usize]),
        }
    }

    fn suits(&self, sx: i32, sy: i32, land: i32) -> bool {
        let (across, down) = self.world.squares(SQUARE);
        if sx < 0 || sy < 0 || sx >= across || sy >= down {
            return false;
        }
        let s = self.animal_square(sx, sy);
        let (plain, light, deep) =
            (self.animal_data("PLAIN_TREES", 1), self.animal_data("LIGHT_TREES", 4), self.animal_data("DEEP_TREES", 8));
        let trees = match land {
            land::PLAIN => plain..light - 1,
            land::LIGHTFOREST => light - 1..deep - 1,
            land::DEEPFOREST => deep..MANY_TREES,
            _ => 0..i32::MAX,
        };
        match land {
            land::TOWN => s.town && s.dark == 0,
            land::DARK => s.dark > GROUND_TO_STAY,
            _ => trees.contains(&s.trees) && s.grass > GROUND_TO_STAY,
        }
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

    /// Where the nearest soldier, specialist or hunter within `r` cells of `p` is. Nobody
    /// else frightens animals.
    fn armed_near(&self, p: Pos, r: usize) -> Option<Pos> {
        Spiral::get().up_to(r).iter().skip(1).find_map(|e| {
            let c = p.offset(e.dx as i32, e.dy as i32);
            if !self.world.inside(c) {
                return None;
            }
            let o = self.world.map_obj[self.world.idx(c)];
            match self.entities.get(o).map(|e| &e.kind) {
                Some(Kind::Settler(s)) if s.visible => {
                    let armed = matches!(crate::military::warrior_type(s.stype), 1..=7);
                    (armed || s.stype == HUNTER).then_some(c)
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

    /// Whether a hunter sees something in his work area (see `hunter_next`).
    pub(crate) fn sees_game(&self, b: Id, bld: &crate::entity::Building, info: &wusel_formats::gamedata::BuildingInfo) -> bool {
        let Some(at) = self.entities.get(b).map(|e| e.pos) else { return false };
        let center = at.offset(bld.work_center.0, bld.work_center.1);
        let radius = info.working_area_radius.max(1);
        self.huntable(self.entity_eco(b)).any(|p| p.dist(center) <= radius)
    }

    /// Where the animals are that can be hunted in a sector.
    pub fn huntable(&self, eco: u32) -> impl Iterator<Item = Pos> + '_ {
        let alive = self.animals.iter().filter(|(_, a)| !matches!(a.state, AState::Dead { .. }));
        alive.filter(move |(_, a)| self.species(a.species).huntable && self.eco_of(a.pos) == eco).map(|(_, a)| a.pos)
    }

    /// Hunter hut work check (search `VENISON`): the nearest free huntable animal within the
    /// radius of the working area that stands in the hut's eco-sector is reserved and hunted.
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
            .max(1);
        let eco = self.entity_eco(b);
        let found = self
            .animals
            .iter()
            .filter(|(_, a)| {
                a.hunter == 0
                    && !matches!(a.state, AState::Dead { .. })
                    && a.pos.dist(center) <= radius
                    && self.species(a.species).huntable
                    && self.eco_of(a.pos) == eco
            })
            .min_by_key(|(_, a)| a.pos.dist(center))
            .map(|(slot, a)| (slot, a.pos));
        let Some(hut) = self.entities.building_mut(b) else {
            return Next::Wait(31);
        };
        // (hunters do not look for cells as the others do: here it is how often nothing was there)
        let missed = &mut hut.search[0].0;
        let Some((slot, c)) = found else {
            *missed = missed.saturating_add(1);
            if *missed == NO_ANIMALS {
                self.notice(owner, at, crate::notices::Notice::NoAnimals);
            }
            return Next::Wait(31);
        };
        *missed = 0;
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

    /// Is the hunter near enough to shoot at what he is after?
    pub(crate) fn in_shot(&self, id: Id, run: &JobRun, at: Pos) -> Option<Pos> {
        let e = self.entities.get(id)?;
        let Kind::Settler(s) = &e.kind else { return None };
        if s.stype != HUNTER || self.settler_values(e.tribe, HUNTER)?.anim_lists.get(1) != Some(&run.list) {
            return None;
        }
        run.target.filter(|t| t.dist(at) < SHOT)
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
