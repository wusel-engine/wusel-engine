//! Trees, stone heaps and the working-area search.

use crate::entity::{DecoObj, Id, Kind};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::ids::{building, object};
use crate::notices::Notice;
use crate::world::{cost, flag, ground};
use std::sync::OnceLock;
use wusel_formats::defines::{self, MAP_OBJECT_TYPES};

pub const RES_STONE: u8 = 0x60;
pub const RES_WOOD: u8 = 0x70;
const DECO_TICKS: u32 = 31;
/// (every kind of tree takes the same ground)
const ANY_TREE: u16 = 1;

pub fn object_name(obj: u16) -> &'static str {
    defines::name(MAP_OBJECT_TYPES, obj as i32).unwrap_or("")
}

/// What is asked all the time about the objects, by number.
fn known(obj: u16) -> (bool, Option<u8>) {
    static ALL: OnceLock<Vec<(bool, Option<u8>)>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let of = |obj: i32| {
            let n = defines::name(MAP_OBJECT_TYPES, obj).unwrap_or("");
            let tree = n.starts_with("OBJECT_TREE") || n.starts_with("OBJECT_DARKTREE");
            (tree, n.strip_prefix("OBJECT_STONEMINE1_").and_then(|s| s.parse().ok()))
        };
        (0..=MAP_OBJECT_TYPES.iter().map(|e| e.0).max().unwrap_or(0)).map(of).collect()
    });
    all.get(usize::from(obj)).copied().unwrap_or_default()
}

pub fn is_tree(obj: u16) -> bool {
    known(obj).0
}

/// Quarryable stone heap `STONEMINE1_nn`: its size nn (0..12).
pub fn stone_size(obj: u16) -> Option<u8> {
    known(obj).1
}

/// Is this resource byte something in the rock (coal, iron, gold, sulfur, stone), even if used up?
fn is_ore(r: u8) -> bool {
    (1..=5).contains(&(r >> 4))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Search {
    Tree,
    TreeSeedPos,
    /// Maya/Trojan variant: desert allowed too.
    TreeSeedPosDesert,
    Stone,
    Water,
    Fish,
    Grain,
    GrainSeedPos,
    Vine,
    VineSeedPos,
    Agave,
    AgaveSeedPos,
    Sunflower,
    SunflowerSeedPos,
    Hive,
    HiveSeedPos,
    Other(i32),
}

impl Search {
    /// From the define translator's search type number.
    pub fn from_id(id: i32) -> Self {
        match id {
            1 => Search::Fish,
            2 => Search::GrainSeedPos,
            3 => Search::Grain,
            4 => Search::AgaveSeedPos,
            5 => Search::Agave,
            6 => Search::TreeSeedPos,
            7 => Search::TreeSeedPosDesert,
            8 => Search::Tree,
            9 => Search::VineSeedPos,
            10 => Search::Vine,
            11 => Search::HiveSeedPos,
            12 => Search::Hive,
            15 => Search::Stone,
            17 => Search::Water,
            25 => Search::SunflowerSeedPos,
            26 => Search::Sunflower,
            x => Search::Other(x),
        }
    }
}

impl Search {
    /// Offset from the found cell to the cell where the worker stands
    /// (the original's search table).
    pub fn work_offset(self) -> (i32, i32) {
        match self {
            Search::Stone => (2, 2),
            Search::Tree | Search::Vine => (1, 1),
            Search::Hive => (0, 1),
            Search::Agave | Search::Sunflower | Search::Other(14) => (0, -1),
            Search::TreeSeedPos | Search::TreeSeedPosDesert | Search::VineSeedPos => (-1, -1),
            Search::AgaveSeedPos
            | Search::SunflowerSeedPos
            | Search::HiveSeedPos
            | Search::Other(13) => (0, -1),
            _ => (0, 0),
        }
    }
}

impl Game {
    /// Map load: grown trees and stone heaps become resources. What the map has in the ground
    /// there stays, as in the original.
    pub fn init_nature(&mut self) {
        for i in 0..self.world.cells() {
            let o = self.world.deco[i];
            if o == 0 {
                continue;
            }
            if is_tree(o) {
                self.world.deco_stage[i] = 3;
            }
            if is_ore(self.world.resource[i]) {
                continue;
            }
            if is_tree(o) {
                self.world.resource[i] = RES_WOOD | 1;
            } else if let Some(n) = stone_size(o) {
                self.world.resource[i] = RES_STONE | (n + 1).min(15);
            }
        }
    }

    /// What stands at cell `i` to be felled or broken, as a resource byte: [`RES_WOOD`],
    /// [`RES_STONE`] or 0. In the original a tree or a heap of stones above ore is worth nothing
    /// to anybody; with `Tweaks::small_repairs` it is like any other, and the ore stays.
    pub fn stands_at(&self, i: usize) -> u8 {
        let r = self.world.resource[i];
        let o = self.world.deco[i];
        match r & 0xF0 {
            RES_WOOD | RES_STONE => r,
            _ if o == 0 || !self.tweaks.small_repairs || !is_ore(r) => 0,
            _ if is_tree(o) => if self.world.deco_stage[i] == 3 { RES_WOOD | 1 } else { 0 },
            _ => stone_size(o).map_or(0, |n| RES_STONE | (n + 1).min(15)),
        }
    }

    /// A grown tree at cell `i` has wood. (The original forgets the ore below it.)
    fn has_wood(&mut self, i: usize) {
        if !(self.tweaks.small_repairs && is_ore(self.world.resource[i])) {
            self.world.resource[i] = RES_WOOD | 1;
        }
    }

    /// The tree or the stones at cell `i` are used up; ore below them stays.
    pub(crate) fn used_up(&mut self, i: usize) {
        if !is_ore(self.world.resource[i]) {
            self.world.resource[i] = 0;
        }
    }

    /// The ground an object of this type takes (objectInfo.xml): does it only repel (crops), how
    /// many rings block (its own cell is the first), up to which ring nothing may be built.
    fn object_rings(&self, obj: u16) -> (bool, usize, usize) {
        match self.rules().data.objects.get(&(obj as i32)) {
            Some(o) if o.repellent => (true, 0, 1),
            Some(o) => {
                let blocking = o.blocking.clamp(0, 8) as usize;
                (false, blocking, blocking + o.building.clamp(0, 8) as usize)
            }
            None => (false, 0, 0),
        }
    }

    /// Nothing can be built closer than this to an object of this type.
    pub(crate) fn object_reach(&self, obj: u16) -> usize {
        self.object_rings(obj).2
    }

    /// Cells of the first `rings` rings around `p`, with their ring.
    fn ring_cells(&self, p: Pos, rings: usize) -> Vec<(Pos, usize)> {
        if rings == 0 {
            return Vec::new();
        }
        let near = Spiral::get().up_to(rings - 1);
        let cells = near.iter().map(|e| (p.offset(e.dx as i32, e.dy as i32), e.ring as usize));
        cells.filter(|(c, _)| self.world.inside(*c)).collect()
    }

    /// Does an object of this type fit at `p`, with `extra` more free rings around it?
    pub(crate) fn object_fits(&self, p: Pos, obj: u16, extra: usize) -> bool {
        const TAKEN: u8 = 0x7B;
        let w = &self.world;
        if !w.inside(p) || w.deco[w.idx(p)] != 0 || w.pile[w.idx(p)] != 0 {
            return false;
        }
        let (_, blocking, all) = self.object_rings(obj);
        let near = Spiral::get().up_to((all + extra).max(1) - 1);
        near.iter().all(|e| {
            let c = p.offset(e.dx as i32, e.dy as i32);
            w.inside(c) && {
                let i = w.idx(c);
                w.flags[i] & TAKEN == 0 && (e.ring as usize >= blocking || w.map_obj[i] == 0)
            }
        })
    }

    /// A grown object of any kind at `p`, whatever was there.
    pub(crate) fn place_object(&mut self, p: Pos, obj: u16) {
        let i = self.world.idx(p);
        self.world.deco[i] = obj;
        self.world.deco_stage[i] = 3;
        if is_tree(obj) {
            self.has_wood(i);
        }
        self.world.deco_version += 1;
        self.mark_object(p, obj);
    }

    /// Whatever grows or stands at `p` is gone, with what could be won from it.
    pub(crate) fn remove_object(&mut self, p: Pos) {
        let i = self.world.idx(p);
        let obj = self.world.deco[i];
        if obj == 0 {
            return;
        }
        self.world.deco[i] = 0;
        if matches!(self.world.resource[i] >> 4, 6 | 7) {
            self.world.resource[i] = 0;
        }
        self.world.deco_version += 1;
        self.unmark_object(p, obj);
    }

    /// Mark the ground an object takes at `p`: a tree its own cell and the ring around it
    /// (where nobody can build), a heap of stones two rings, the first of them blocked.
    pub(crate) fn mark_object(&mut self, p: Pos, obj: u16) {
        let (repels, blocking, all) = self.object_rings(obj);
        let cells = self.ring_cells(p, all);
        for &(c, ring) in &cells {
            let i = self.world.idx(c);
            self.world.flags[i] |= flag::DECO;
            if ring < blocking {
                self.world.flags[i] |= flag::BLOCKED;
            }
        }
        if repels {
            let i = self.world.idx(p);
            self.world.flags[i] |= flag::REPELLING;
            self.world.set_move_class(p, cost::REPELLED);
        }
        self.tile_object(&cells, blocking);
    }

    /// An object is gone from `p`: the ground it took is free again.
    pub(crate) fn unmark_object(&mut self, p: Pos, obj: u16) {
        let (repels, blocking, all) = self.object_rings(obj);
        let cells = self.ring_cells(p, all);
        for &(c, ring) in &cells {
            let i = self.world.idx(c);
            // (another object keeps its own cell)
            if ring > 0 && self.world.deco[i] != 0 {
                continue;
            }
            self.world.flags[i] &= !flag::DECO;
            if ring < blocking && self.may_unblock(c) {
                self.world.flags[i] &= !flag::BLOCKED;
            }
        }
        if repels {
            let i = self.world.idx(p);
            self.world.flags[i] &= !flag::REPELLING;
            if self.world.pile[i] == 0 {
                self.world.set_move_class(p, cost::NORMAL);
            }
        }
        self.tile_object(&cells, blocking);
    }

    /// Nothing but an object can have blocked this cell.
    fn may_unblock(&self, c: Pos) -> bool {
        let i = self.world.idx(c);
        ground::props(self.world.ground[i]) & ground::BLOCKED == 0
            && self.world.flags[i] & flag::BUILDING == 0
            && !self.world.near_edge(c, 1)
    }

    fn tile_object(&mut self, cells: &[(Pos, usize)], blocking: usize) {
        let changed: Vec<Pos> = cells.iter().filter(|c| c.1 < blocking).map(|c| c.0).collect();
        if let (false, Some(t)) = (changed.is_empty(), self.tiling.as_mut()) {
            t.update(&self.world, &changed);
        }
    }

    /// Savegames up to format 5: felled trees and used up stones left the ground around them
    /// taken, planted trees did not take it.
    pub(crate) fn repair_objects(&mut self) {
        let mut want = vec![0u8; self.world.cells()];
        for i in 0..want.len() {
            let obj = self.world.deco[i];
            if obj == 0 {
                continue;
            }
            let (_, blocking, all) = self.object_rings(obj);
            for (c, ring) in self.ring_cells(self.world.pos(i), all) {
                want[self.world.idx(c)] |= flag::DECO | if ring < blocking { flag::BLOCKED } else { 0 };
            }
        }
        for (i, want) in want.into_iter().enumerate() {
            let had = self.world.flags[i];
            if had & flag::BUILDING != 0 {
                continue;
            }
            if had & flag::DECO != 0 && want & flag::BLOCKED == 0 && self.may_unblock(self.world.pos(i)) {
                self.world.flags[i] &= !flag::BLOCKED;
            }
            // (nobody is locked in: a cell somebody stands on stays free)
            let want = if self.world.map_obj[i] != 0 { want & !flag::BLOCKED } else { want };
            self.world.flags[i] = self.world.flags[i] & !flag::DECO | want;
        }
    }

    fn rawness(&self, p: Pos) -> i32 {
        let h = |q: Pos| {
            if self.world.inside(q) {
                self.world.height[self.world.idx(q)] as i32
            } else {
                0
            }
        };
        [((1, 0), (-1, 0)), ((1, 1), (-1, -1)), ((0, 1), (0, -1))]
            .iter()
            .map(|&((ax, ay), (bx, by))| (h(p.offset(ax, ay)) - h(p.offset(bx, by))).abs())
            .max()
            .unwrap_or(0)
    }

    pub fn search_target_ok(&self, s: Search, p: Pos, eco: u32) -> bool {
        let w = &self.world;
        if !w.inside(p) {
            return false;
        }
        let i = w.idx(p);
        // the worker's work position must be own connected land (rivers are land); the
        // object itself may stand on blocked cells or outside the territory
        let (ox, oy) = s.work_offset();
        let wp = p.offset(ox, oy);
        let in_eco = w.inside(wp) && self.eco_of(wp) == eco;
        if !in_eco {
            return false;
        }
        match s {
            Search::Tree => {
                self.stands_at(i) & 0xF0 == RES_WOOD && w.flags[i] & (flag::WORK | flag::DARK) == 0
            }
            Search::Stone => {
                self.stands_at(i) & 0xF0 == RES_STONE && w.flags[i] & (flag::WORK | flag::DARK) == 0
            }
            Search::Water => w.ground[i] >> 4 == 6,
            Search::TreeSeedPos | Search::TreeSeedPosDesert => {
                let desert = s == Search::TreeSeedPosDesert;
                std::iter::once((0, 0))
                    .chain(crate::grid::DIRS)
                    .all(|(dx, dy)| {
                        let q = p.offset(dx, dy);
                        if !w.inside(q) {
                            return false;
                        }
                        let g = w.ground[w.idx(q)];
                        (ground::grass_family(g) || (desert && g >> 4 == 4))
                            && g != ground::PAVED_PATH
                    })
                    && self.object_fits(p, ANY_TREE, 0)
            }
            Search::Fish => self.fish_cell(p).is_some() && w.flags[i] & flag::BLOCKED == 0,
            Search::Grain | Search::Vine | Search::Agave | Search::Sunflower => {
                let obj = w.deco[i];
                let kind_ok = match s {
                    Search::Grain => obj == object::WHEAT1 || obj == object::WHEAT2,
                    Search::Vine => obj == object::GRAPE,
                    Search::Agave => obj == object::AGAVE,
                    _ => obj == object::SUNFLOWER,
                };
                kind_ok
                    && w.deco_stage[i] == crate::crops::STAGE_RIPE
                    && w.flags[i] & (flag::WORK | flag::DARK) == 0
            }
            Search::Hive => {
                w.deco[i] == object::HIVE
                    && w.deco_stage[i] == crate::crops::STAGE_RIPE
                    && w.flags[i] & flag::WORK == 0
            }
            Search::GrainSeedPos
            | Search::VineSeedPos
            | Search::AgaveSeedPos
            | Search::SunflowerSeedPos => {
                if w.map_obj[i] != 0 || w.deco[i] != 0 || w.pile[i] != 0 {
                    return false;
                }
                let g = w.ground[i];
                let raw = self.rawness(p);
                let even = raw <= self.slopes().1;
                let ground_ok = match s {
                    Search::GrainSeedPos => ground::grass_family(g) && even,
                    Search::VineSeedPos => {
                        ground::grass_family(g) && raw > 7 && w.shade[i] & 0x0F >= 8
                    }
                    Search::AgaveSeedPos => g >> 4 == 4 && even && g != 29,
                    _ => ground::grass_family(g) && even && g != 29,
                };
                ground_ok
                    && std::iter::once((0, 0))
                        .chain(crate::grid::DIRS)
                        .all(|(dx, dy)| {
                            let q = p.offset(dx, dy);
                            w.inside(q) && w.flags[w.idx(q)] & 0x7F == 0
                        })
            }
            Search::HiveSeedPos => self.object_fits(p, object::HIVE, 0),
            Search::Other(_) => false,
        }
    }

    /// Trees and hives do not stand in rows: he who looks for a place for one wants a few more
    /// free rings around it, by chance.
    fn roomy(&mut self, s: Search, p: Pos) -> bool {
        const MORE: [usize; 8] = [0, 0, 1, 1, 1, 1, 1, 2];
        match s {
            Search::TreeSeedPos | Search::TreeSeedPosDesert => {
                let more = MORE[self.rng.modulo(8) as usize];
                self.object_fits(p, ANY_TREE, more)
            }
            Search::HiveSeedPos => {
                let more = self.rng.modulo(3) as usize;
                self.object_fits(p, object::HIVE, more)
            }
            _ => true,
        }
    }

    /// Fish search: the first water cell within distance 2 of `p` that is
    /// not dark and holds fish.
    pub fn fish_cell(&self, p: Pos) -> Option<Pos> {
        let w = &self.world;
        Spiral::get().up_to(2).iter().find_map(|e| {
            let c = p.offset(e.dx as i32, e.dy as i32);
            if !w.inside(c) {
                return None;
            }
            let i = w.idx(c);
            let fam = w.ground[i] >> 4;
            let r = w.resource[i];
            ((fam == 0 || fam == 6) && w.flags[i] & flag::DARK == 0 && r >> 4 == 0 && r & 15 > 0)
                .then_some(c)
        })
    }

    /// Search the working area of building `b` (kind 0 harvest, 1 plant).
    pub fn search_area(&mut self, b: Id, kind: usize, s: Search) -> Option<Pos> {
        let (owner, at) = self.entities.get(b).map(|e| (e.owner, e.pos))?;
        let bld = self.entities.building(b)?.clone();
        let info = self.building_info(self.tribe_of(owner), bld.btype)?;
        let center = at.offset(bld.work_center.0, bld.work_center.1);
        let radius = info.working_area_radius.clamp(1, 60) as usize;
        let eco = self.entity_eco(b);
        let spiral = Spiral::get();
        let l = spiral
            .up_to(radius.min(crate::grid::SPIRAL_MAX_RING as usize))
            .len() as u32;
        let (mut c0, mut c1) = bld.search[kind];
        let scan = |g: &mut Game, from: u32, n: u32| -> (Option<(u32, Pos)>, u32) {
            let mut k = 0;
            while k < n && from + k < l {
                let e = spiral.entries[(from + k) as usize];
                let p = center.offset(e.dx as i32, e.dy as i32);
                if g.search_target_ok(s, p, eco) && g.roomy(s, p) {
                    return (Some((from + k, p)), k + 1);
                }
                k += 1;
            }
            (None, k)
        };
        let (found0, n0) = scan(self, c0, 75);
        let mut result = None;
        let (mut warn, mut warned) = (false, bld.warned);
        if let Some((idx, p)) = found0 {
            c0 = 0;
            let _ = idx;
            result = Some(p);
        } else {
            c0 += n0;
            let (found1, n1) = scan(self, c1, 50);
            if let Some((idx, p)) = found1 {
                if idx <= 150 || c0 >= 150 {
                    c0 = 0;
                }
                c1 = idx;
                result = Some(p);
            } else {
                c1 += n1;
                if c0 >= l {
                    // the whole area is empty: said the second time
                    if kind == 0 {
                        warn = bld.warned;
                        warned = !bld.warned;
                    }
                    c0 = 0;
                    c1 = 0;
                } else if c1 >= l {
                    c1 = 0;
                }
            }
        }
        if result.is_some() {
            self.work_offset = s.work_offset();
            warned = false;
        }
        if warn {
            match building::canonical(bld.btype) {
                building::WOODCUTTERHUT => self.notice(owner, at, Notice::NoWood),
                building::STONECUTTERHUT => self.notice(owner, at, Notice::NoStone),
                building::FISHERHUT => self.notice(owner, at, Notice::NoFish),
                _ => {}
            }
        }
        let bm = self.entities.building_mut(b)?;
        bm.warned = warned;
        bm.search[kind] = (c0, c1);
        if kind == 1 && result.is_some() {
            bm.search[0] = (0, 0);
        }
        result
    }

    /// Make the object at `p` an updating entity (if not already).
    fn deco_entity(&mut self, p: Pos) -> Option<Id> {
        // find an existing one at this cell
        let i = self.world.idx(p);
        let obj = self.world.deco[i];
        if obj == 0 {
            return None;
        }
        if let Some(id) = self
            .entities
            .iter()
            .find(|e| e.pos == p && matches!(e.kind, Kind::Deco(_)))
            .map(|e| e.id)
        {
            return Some(id);
        }
        let stage = self.world.deco_stage[i];
        let id = self.entities.create(
            0,
            0,
            p,
            Kind::Deco(DecoObj {
                obj,
                stage,
                timer: 0,
            }),
        )?;
        Some(id)
    }

    /// A worker hit the object at `p` (WORK_ON_ENTITY): trees fall stage by stage.
    /// Returns false if the object cannot be worked on (hive not full, crop not ripe).
    pub fn work_on_object(&mut self, p: Pos) -> bool {
        if !self.world.inside(p) {
            return false;
        }
        if let Some(r) = self.shoot_animal_at(p) {
            return r; // hunter (animals.rs)
        }
        let i = self.world.idx(p);
        let obj = self.world.deco[i];
        if obj == object::HIVE {
            return self.harvest_hive(p);
        }
        if crate::crops::is_crop(obj) {
            return self.world.deco_stage[i] == crate::crops::STAGE_RIPE;
        }
        if !is_tree(obj) {
            return true;
        }
        let st = self.world.deco_stage[i];
        if st == 3 {
            self.used_up(i);
        }
        if (3..8).contains(&st) {
            self.world.deco_stage[i] = st + 1;
            self.world.deco_version += 1;
        }
        true
    }

    /// Somebody leaves his work at `p` for good. A tree that was struck already has no wood any
    /// more: nobody comes back for it, and it shuts its field for ever. With
    /// `Tweaks::small_repairs` it stands again as before.
    pub(crate) fn leave_object(&mut self, p: Pos) {
        let i = self.world.idx(p);
        if self.tweaks.small_repairs && is_tree(self.world.deco[i]) && (4..9).contains(&self.world.deco_stage[i]) {
            self.world.deco_stage[i] = 3;
            self.has_wood(i);
            self.world.deco_version += 1;
        }
    }

    /// RESOURCE_GATHERING: take one unit from the object at `p`.
    pub fn gather_from(&mut self, p: Pos) -> bool {
        if !self.world.inside(p) {
            return false;
        }
        let i = self.world.idx(p);
        let obj = self.world.deco[i];
        if crate::crops::is_crop(obj) {
            return self.harvest_crop(p);
        }
        if is_tree(obj) {
            let st = self.world.deco_stage[i];
            if (4..9).contains(&st) {
                self.world.deco_stage[i] = 9;
                self.world.deco_version += 1;
                if let Some(id) = self.deco_entity(p) {
                    if let Some(Kind::Deco(d)) = self.entities.get_mut(id).map(|e| &mut e.kind) {
                        d.stage = 9;
                        d.timer = 0;
                    }
                    self.sched.register(id, DECO_TICKS);
                }
                return true;
            }
            return false;
        }
        if let Some(n) = stone_size(obj) {
            let r = self.stands_at(i);
            if r & 0xF0 != RES_STONE || r & 15 == 0 {
                return false;
            }
            let left = (r & 15) - 1;
            if left == 0 || n == 0 {
                self.world.deco[i] = 0;
                self.used_up(i);
                self.unmark_object(p, obj);
            } else {
                if !is_ore(self.world.resource[i]) {
                    self.world.resource[i] = RES_STONE | left;
                }
                let name = format!("OBJECT_STONEMINE1_{:02}", n - 1);
                let v = self.rules().names().g(&name);
                if v > 0 {
                    self.world.deco[i] = v as u16;
                }
            }
            self.world.deco_version += 1;
            return true;
        }
        self.take_carcass(p) // hunter (animals.rs)
    }

    /// A forester of `tribe` puts a sapling at `p`. Every people has its own trees: Romans and
    /// Vikings spruces, Mayas and Trojans others on sand than on grass.
    pub fn plant_tree_of(&mut self, p: Pos, tribe: u8) {
        if !self.world.inside(p) {
            return;
        }
        let sand = self.world.ground[self.world.idx(p)] >> 4 == 4;
        let dice = self.rng.modulo(8) as u16;
        // (TREE01A..TREE11B are object ids 1..22)
        let first = match crate::folk::kin(tribe) {
            2 | 4 if sand => 11,
            2 => 13,
            4 if dice & 6 != 0 => 15,
            4 => 17,
            _ => 9,
        };
        self.put_sapling(p, first + (dice & 1));
    }

    /// A sapling of any kind at `p`.
    pub fn plant_tree(&mut self, p: Pos) {
        let obj = 1 + self.rng.modulo(22) as u16;
        self.put_sapling(p, obj);
    }

    fn put_sapling(&mut self, p: Pos, obj: u16) {
        if !self.world.inside(p) {
            return;
        }
        let i = self.world.idx(p);
        // nothing grows into a settler who stepped onto the spot meanwhile
        // (he would stand inside the trunk, the cell blocked under him)
        if self.world.deco[i] != 0 || self.world.map_obj[i] != 0 {
            return;
        }
        self.world.deco[i] = obj;
        self.world.deco_stage[i] = 0;
        self.world.deco_version += 1;
        self.mark_object(p, obj);
        if let Some(id) = self.entities.create(
            0,
            0,
            p,
            Kind::Deco(DecoObj {
                obj,
                stage: 0,
                timer: 0,
            }),
        ) {
            self.sched.register(id, DECO_TICKS);
        }
    }

    /// Growing and felled trees (every 31 ticks).
    pub fn update_deco(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let p = e.pos;
        let Kind::Deco(d) = e.kind.clone() else {
            return;
        };
        let i = self.world.idx(p);
        if self.world.deco[i] != d.obj {
            self.kill(id);
            return;
        }
        if !is_tree(d.obj) {
            self.update_plant(id, p, d);
            return;
        }
        let mut d = d;
        d.timer += 1;
        let mut remove = false;
        match d.stage {
            0..=2 => {
                if d.timer as i32 >= self.numbers().tree_stage {
                    d.stage += 1;
                    d.timer = 0;
                    if d.stage == 3 {
                        self.has_wood(i);
                        remove = true; // grown: becomes a static object
                    }
                }
            }
            9 => {
                if d.timer >= 2 {
                    d.stage = 10;
                    d.timer = 0;
                }
            }
            10..=13 => {
                if d.timer >= 2 {
                    d.stage += 1;
                    d.timer = 0;
                }
                if d.stage > 13 {
                    self.world.deco[i] = 0;
                    self.unmark_object(p, d.obj);
                    remove = true;
                }
            }
            _ => {}
        }
        // 10..13: the stump's disappearing frames (the renderer shows them)
        self.world.deco_stage[i] = d.stage.min(13);
        self.world.deco_version += 1;
        if let Some(e) = self.entities.get_mut(id) {
            e.kind = Kind::Deco(d);
        }
        if remove {
            self.kill(id);
        } else {
            self.sched.register(id, DECO_TICKS);
        }
    }

    pub fn kill(&mut self, id: Id) {
        if let Some(e) = self.entities.get_mut(id) {
            e.alive = false;
        }
        self.sched.bury(id);
    }
}
