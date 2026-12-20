//! Non-military spells of the four normal tribes: gift of goods, convert
//! goods, the food spells (more fish, more game, faster crops, restock
//! mines), terrain, more resources and rain of stone. The military spells
//! are in magic.rs, which calls [`Game::cast_civil_spell`] for the
//! others. Parameters come from `Magic.cfg` with the engine defaults of
//! for the arrays the HE file lacks.

use crate::entity::{Id, Kind, PileRole};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::ids::{good, house};
use crate::magic::spell;
use crate::world::{flag, ground};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const TRIBES: [&str; 5] = ["Roman", "Viking", "Maya", "Dark", "Trojan"];

/// Engine defaults, same for every tribe.
const PRESENT_GOODS: [i32; 8] = [7, 32, 20, 14, 34, 8, 25, 18];
const PRESENT_CHANCES: [i32; 8] = [125, 250, 375, 500, 625, 750, 875, 1000];
const PRESENT_AMOUNTS: [i32; 8] = [8, 8, 6, 6, 4, 4, 4, 4];
/// `ConvertGood<T>Src/Dst` defaults per tribe (good ids).
const CONVERT: [(i32, i32); 5] = [(11, 32), (32, 20), (7, 14), (7, 14), (33, 20)];
/// `Terrain<T>Src/Dst` defaults per tribe (ground types).
const TERRAIN: [(i32, i32); 5] = [(80, 16), (64, 16), (16, 64), (16, 64), (16, 144)];
/// Ticks between two rings of a terrain conversion.
pub const TERRAIN_RING_TICKS: u32 = 7;

/// A terrain conversion spreading ring by ring.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerrainJob {
    pub next: u32,
    pub center: Pos,
    pub ring: u8,
    pub radius: u8,
    pub src: u8,
    pub dst: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SpellState {
    /// Crops growing faster (Maya food spell): entity → (uid, until).
    pub fast_crops: BTreeMap<Id, (u32, u32)>,
    pub terrain: Vec<TerrainJob>,
}

impl Game {
    fn magic_cfg(&self, key: &str, tribe: u8) -> Option<wusel_formats::cfg::Value> {
        let t = TRIBES.get(tribe as usize).copied().unwrap_or("Roman");
        self.rules()
            .config
            .get("MAGIC", &format!("{key}{t}"))
            .cloned()
    }

    fn magic_list(&self, key: &str, tribe: u8, default: &[i32; 8]) -> [i32; 8] {
        let mut out = *default;
        if let Some(wusel_formats::cfg::Value::Array(v)) = self.magic_cfg(key, tribe) {
            for (o, x) in out.iter_mut().zip(v) {
                *o = x;
            }
        }
        out
    }

    /// Execute spell `k` of the player's tribe at `at` without a priest
    /// and free of mana (like the script's `Magic.CastSpell`; counters and
    /// events are the caller's).
    pub fn cast_spell_free(&mut self, player: u8, k: u8, at: Pos) {
        if k > 7 || !self.world.inside(at) {
            return;
        }
        let tribe = self.tribe_of(player);
        self.cast_effect(0, player, tribe, k, at);
    }

    /// Effects of the non-military spells (called by `cast_effect`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cast_civil_spell(
        &mut self,
        owner: u8,
        tribe: u8,
        k: u8,
        at: Pos,
        radius: i32,
        limit: usize,
        dur: u32,
    ) {
        if tribe == crate::military::DARK_TRIBE || tribe > 4 {
            return;
        }
        match (tribe, k) {
            (_, spell::GIFT) => self.spell_gift(tribe, at, radius, limit),
            (_, spell::CONVERT_GOODS) => self.spell_convert(owner, tribe, at, radius, limit),
            (0, spell::FOOD) => self.spell_more_fish(at, radius, limit),
            (1, spell::FOOD) => {
                self.spawn_game(at, radius, limit);
            }
            (2, spell::FOOD) => self.spell_faster_crops(at, radius, limit, dur),
            (4, spell::FOOD) => self.spell_restock_mines(owner, at, radius, limit),
            (_, spell::TERRAIN) => {
                let (ts, td) = TERRAIN[tribe as usize];
                let s = self.magic_key(tribe, "Terrain", "Src", ts).clamp(0, 255) as u8;
                let d = self.magic_key(tribe, "Terrain", "Dst", td).clamp(0, 255) as u8;
                self.spells.terrain.push(TerrainJob {
                    next: self.tick,
                    center: at,
                    ring: 0,
                    radius: radius.clamp(0, 30) as u8,
                    src: s,
                    dst: d,
                });
            }
            (0, spell::SPECIAL) => self.spell_more_resources(at, radius, limit),
            (2, spell::SPECIAL) => self.spell_rain_of_stone(at, radius, limit),
            _ => {}
        }
    }

    /// A random cell of the spiral area (radius `r`) passing `ok`, up to 16 tries.
    fn random_cell(&mut self, at: Pos, r: i32, ok: impl Fn(&Game, Pos) -> bool) -> Option<Pos> {
        let sp = Spiral::get();
        let n = sp
            .up_to(r.clamp(0, crate::grid::SPIRAL_MAX_RING) as usize)
            .len() as u32;
        for _ in 0..16 {
            let e = sp.entries[self.rng.modulo(n) as usize];
            let c = at.offset(e.dx as i32, e.dy as i32);
            if self.world.inside(c) && ok(self, c) {
                return Some(c);
            }
        }
        None
    }

    /// Free grass-like cell for a pile or a stone object.
    fn free_grass(&self, c: Pos) -> bool {
        let i = self.world.idx(c);
        let g = self.world.ground[i];
        ground::grass_family(g)
            && g != ground::DUSTY_PATH
            && g != ground::PAVED_PATH
            && self.world.deco[i] == 0
            && self.world.pile[i] == 0
            && self.world.map_obj[i] == 0
            && self.world.flags[i]
                & (flag::BLOCKED | flag::BUILDING | flag::REPELLING | flag::WORK | flag::DARK)
                == 0
    }

    /// Gift of goods: `limit` piles drawn from the `Present*` tables.
    fn spell_gift(&mut self, tribe: u8, at: Pos, r: i32, limit: usize) {
        let goods = self.magic_list("PresentGoods", tribe, &PRESENT_GOODS);
        let chances = self.magic_list("PresentChances", tribe, &PRESENT_CHANCES);
        let amounts = self.magic_list("PresentAmounts", tribe, &PRESENT_AMOUNTS);
        for _ in 0..limit {
            let v = self.rng.modulo(1000) as i32;
            let k = chances.iter().position(|&c| v < c).unwrap_or(7);
            let g = goods[k];
            if g <= 0 || g as usize >= good::COUNT {
                continue;
            }
            let Some(c) = self.random_cell(at, r, |g, c| g.free_grass(c)) else {
                continue;
            };
            self.create_pile(
                c,
                g as u8,
                amounts[k].clamp(1, 8) as u8,
                PileRole::Anywhere,
                0,
            );
        }
    }

    /// Convert goods: up to `limit` units of the caster's piles of the
    /// source good in the radius become the destination good.
    fn spell_convert(&mut self, owner: u8, tribe: u8, at: Pos, r: i32, limit: usize) {
        let (ds, dd) = CONVERT[tribe as usize];
        let src = self
            .magic_key(tribe, "ConvertGood", "Src", ds)
            .clamp(0, 255) as u8;
        let dst = self
            .magic_key(tribe, "ConvertGood", "Dst", dd)
            .clamp(0, 255) as u8;
        if src == 0 || dst == 0 || dst as usize >= good::COUNT {
            return;
        }
        let mut left = limit;
        let cells: Vec<Pos> = Spiral::get()
            .up_to(r.clamp(0, 30) as usize)
            .iter()
            .map(|e| at.offset(e.dx as i32, e.dy as i32))
            .filter(|c| self.world.inside(*c))
            .collect();
        for c in cells {
            if left == 0 {
                break;
            }
            let pid = self.world.pile[self.world.idx(c)];
            if !self
                .entities
                .get(pid)
                .is_some_and(|e| e.alive && e.owner == owner)
            {
                continue;
            }
            let Some(p) = self.entities.pile(pid).cloned() else {
                continue;
            };
            if p.good != src || p.role == PileRole::Site {
                continue;
            }
            let n = (p.available() as usize).min(left);
            if n == 0 {
                continue;
            }
            left -= n;
            let whole = matches!(p.role, PileRole::Anywhere | PileRole::Storage)
                && p.leaving == 0
                && p.coming == 0
                && n == p.amount as usize;
            if whole {
                self.entities.pile_mut(pid).unwrap().good = dst;
                continue;
            }
            self.entities.pile_mut(pid).unwrap().amount -= n as u8;
            self.release_slot_if_empty(pid);
            self.drop_goods(c, dst, n as u8);
        }
    }

    /// `<prefix><Tribe><suffix>` of `[MAGIC]`, e.g. `ConvertGoodRomanSrc`.
    fn magic_key(&self, tribe: u8, prefix: &str, suffix: &str, default: i32) -> i32 {
        let t = TRIBES[tribe as usize];
        self.rules()
            .config
            .int("MAGIC", &format!("{prefix}{t}{suffix}"), default)
    }

    /// Roman food spell: water cells in the radius get 1..3 more fish
    /// until `limit` fish were added.
    fn spell_more_fish(&mut self, at: Pos, r: i32, limit: usize) {
        let mut left = limit as i32;
        for e in Spiral::get().up_to(r.clamp(0, 30) as usize) {
            if left <= 0 {
                break;
            }
            let c = at.offset(e.dx as i32, e.dy as i32);
            if !self.world.inside(c) {
                continue;
            }
            let i = self.world.idx(c);
            let fam = self.world.ground[i] >> 4;
            let res = self.world.resource[i];
            if !(fam == 0 || fam == 6) || res >> 4 != 0 || self.world.flags[i] & flag::DARK != 0 {
                continue;
            }
            let add = (1 + self.rng.modulo(3) as i32).min(left);
            let new = ((res & 15) as i32 + add).min(15);
            left -= new - (res & 15) as i32;
            self.world.resource[i] = new as u8;
        }
    }

    /// Maya food spell: up to `limit` growing crops in the radius update
    /// every `31·FasterCropsDecrease256/256` ticks for the duration.
    fn spell_faster_crops(&mut self, at: Pos, r: i32, limit: usize, dur: u32) {
        let until = self.tick + dur;
        let crops: Vec<(Id, u32)> = self
            .entities
            .iter()
            .filter(|e| e.alive && e.pos.dist(at) <= r)
            .filter(|e| {
                matches!(&e.kind, Kind::Deco(d)
                    if crate::crops::is_crop(d.obj) && d.stage < crate::crops::STAGE_RIPE)
            })
            .map(|e| (e.id, e.uid))
            .take(limit)
            .collect();
        for (id, uid) in crops {
            self.spells.fast_crops.insert(id, (uid, until));
        }
    }

    /// Update period of a plant entity (crops.rs).
    pub(crate) fn plant_period(&mut self, id: Id, normal: u32) -> u32 {
        let Some(&(uid, until)) = self.spells.fast_crops.get(&id) else {
            return normal;
        };
        let live = self
            .entities
            .get(id)
            .is_some_and(|e| e.alive && e.uid == uid);
        if !live || until <= self.tick {
            self.spells.fast_crops.remove(&id);
            return normal;
        }
        let f = self
            .rules()
            .config
            .int("MAGIC", "FasterCropsDecrease256", 128)
            .clamp(1, 256) as u32;
        (normal * f / 256).max(1)
    }

    /// Trojan food spell: up to `limit` own mines in the radius get their
    /// food piles filled.
    fn spell_restock_mines(&mut self, owner: u8, at: Pos, r: i32, limit: usize) {
        let mines: Vec<Id> = Spiral::get()
            .up_to(r.clamp(0, 30) as usize)
            .iter()
            .map(|e| at.offset(e.dx as i32, e.dy as i32))
            .filter(|c| self.world.inside(*c))
            .map(|c| self.world.map_obj[self.world.idx(c)])
            .filter(|&o| {
                self.entities
                    .get(o)
                    .is_some_and(|e| e.owner == owner && e.alive)
                    && self.entities.building(o).is_some_and(|b| {
                        b.site.is_none()
                            && self
                                .building_info(self.tribe_of(owner), b.btype)
                                .is_some_and(|i| i.house_kind == house::MINE)
                    })
            })
            .take(limit)
            .collect();
        for m in mines {
            let piles = self
                .entities
                .building(m)
                .map_or(Vec::new(), |b| b.piles.clone());
            for p in piles {
                if let Some(pl) = self.entities.pile_mut(p) {
                    if pl.role == PileRole::Deliver
                        && matches!(pl.good, good::BREAD | good::FISH | good::MEAT)
                    {
                        pl.amount = 8u8.saturating_sub(pl.coming).max(pl.amount);
                    }
                }
            }
        }
    }

    /// Roman special: mountain resources in the radius grow by
    /// `amount/4 + 1..4` (max 15) until `limit` units were added.
    fn spell_more_resources(&mut self, at: Pos, r: i32, limit: usize) {
        let mut left = limit as i32;
        for e in Spiral::get().up_to(r.clamp(0, 30) as usize) {
            if left <= 0 {
                break;
            }
            let c = at.offset(e.dx as i32, e.dy as i32);
            if !self.world.inside(c) {
                continue;
            }
            let i = self.world.idx(c);
            let res = self.world.resource[i];
            let (kind, amount) = (res >> 4, (res & 15) as i32);
            if !(1..=5).contains(&kind) || !(1..=14).contains(&amount) {
                continue;
            }
            let add = (amount / 4 + 1 + self.rng.modulo(4) as i32).min(left);
            let new = (amount + add).min(15);
            left -= new - amount;
            self.world.resource[i] = (kind << 4) | new as u8;
        }
    }

    /// Maya special: `limit` stone heaps of 8..11 stones on free grass
    /// cells in the radius.
    fn spell_rain_of_stone(&mut self, at: Pos, r: i32, limit: usize) {
        let rules = self.rules();
        let mut changed = Vec::new();
        for _ in 0..limit {
            let n = 8 + self.rng.modulo(4) as u8;
            let Some(c) = self.random_cell(at, r, |g, c| g.free_grass(c)) else {
                continue;
            };
            let obj = rules.names().g(&format!("OBJECT_STONEMINE1_{:02}", n - 1));
            if obj <= 0 {
                continue;
            }
            let i = self.world.idx(c);
            self.world.deco[i] = obj as u16;
            self.world.deco_stage[i] = 3;
            self.world.resource[i] = crate::nature::RES_STONE | n;
            self.world.flags[i] |= flag::BLOCKED | flag::DECO;
            changed.push(c);
        }
        if !changed.is_empty() {
            self.world.deco_version += 1;
            if let Some(t) = self.tiling.as_mut() {
                t.update(&self.world, &changed);
            }
        }
    }

    /// Running spell effects (terrain rings), once per tick.
    pub fn spells_tick(&mut self) {
        if self.spells.terrain.is_empty() {
            return;
        }
        let tick = self.tick;
        let jobs = std::mem::take(&mut self.spells.terrain);
        let mut keep = Vec::new();
        for mut j in jobs {
            if j.next > tick {
                keep.push(j);
                continue;
            }
            self.terrain_ring(&j);
            if j.ring < j.radius {
                j.ring += 1;
                j.next = tick + TERRAIN_RING_TICKS;
                keep.push(j);
            }
        }
        keep.append(&mut self.spells.terrain);
        self.spells.terrain = keep;
    }

    /// Convert the cells of one ring whose ground family is the source's.
    fn terrain_ring(&mut self, j: &TerrainJob) {
        let sp = Spiral::get();
        let r = j.ring as usize;
        let ring = &sp.entries[sp.first(r)..=sp.last(r)];
        let n = self.world.size;
        let mut changed = Vec::new();
        for e in ring {
            let c = j.center.offset(e.dx as i32, e.dy as i32);
            if c.x <= 0 || c.y <= 0 || c.x >= n - 1 || c.y >= n - 1 {
                continue;
            }
            let i = self.world.idx(c);
            let g = self.world.ground[i];
            if g >> 4 != j.src >> 4
                || g == ground::DUSTY_PATH
                || g == ground::PAVED_PATH
                || self.world.flags[i] & (flag::BUILDING | flag::DARK) != 0
            {
                continue;
            }
            let was = ground::props(g) & ground::BLOCKED != 0;
            let now = ground::props(j.dst) & ground::BLOCKED != 0;
            if now && !was && (self.world.map_obj[i] != 0 || self.world.pile[i] != 0) {
                continue;
            }
            self.world.ground[i] = j.dst;
            self.world.note_ground(i);
            if now {
                self.world.flags[i] |= flag::BLOCKED;
            } else if was && self.world.deco[i] == 0 {
                self.world.flags[i] &= !flag::BLOCKED;
            }
            changed.push(c);
        }
        if !changed.is_empty() {
            self.world.ground_version += 1;
            if let Some(t) = self.tiling.as_mut() {
                t.update(&self.world, &changed);
            }
        }
    }
}
