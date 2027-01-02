//! Non-military spells of the four normal tribes: gift of goods, convert
//! goods, the food spells (more fish, more game, faster crops, restock
//! mines), terrain, more resources and rain of stone. The military spells
//! are in magic.rs, which calls [`Game::cast_civil_spell`] for the
//! others. Parameters come from `Magic.cfg`, with the engine's defaults for
//! the arrays that file lacks.

use crate::entity::{Id, Kind, PileRole};
use crate::game::Game;
use crate::grid::{DIRS, Pos, Spiral};
use crate::ids::{good, house};
use crate::magic::spell;
use crate::world::{flag, ground};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Engine defaults, same for every tribe.
const PRESENT_GOODS: [i32; 8] = [7, 32, 20, 14, 34, 8, 25, 18];
const PRESENT_CHANCES: [i32; 8] = [125, 250, 375, 500, 625, 750, 875, 1000];
const PRESENT_AMOUNTS: [i32; 8] = [8, 8, 6, 6, 4, 4, 4, 4];
/// `ConvertGood<T>Src/Dst` defaults per tribe (good ids).
const CONVERT: [(i32, i32); 5] = [(11, 32), (32, 20), (7, 14), (7, 14), (33, 20)];
/// The files of the game have 4 to 6 units, which turn 8 to 10: from so many on a number is one that a
/// balance has set, and it is kept to the unit.
const CONVERT_ALL: usize = 11;
/// `Terrain<T>Src/Dst` defaults per tribe (ground types).
const TERRAIN: [(i32, i32); 5] = [(80, 16), (64, 16), (16, 64), (16, 64), (16, 144)];
/// The terrain spell melts snow (first number to the second), and on dark land it reaches so far.
const SNOW: (u8, u8) = (0x80, 0x20);
const GREEN_RADIUS: i32 = 5;

/// Type of the cells of a ground family (type / 16) next to those of another one.
fn border(own: u8, other: u8) -> Option<u8> {
    Some(match (own, other) {
        (1, 2) => 0x11,
        (1, 4) => 0x14,
        (1, 5) => 0x15,
        (1, 9) => 0x17,
        (2, 1) => 0x21,
        (2, 8) => 0x23,
        (4, 1) => 0x41,
        (5, 1) => 0x51,
        (8, 2) => 0x81,
        (9, 1) => 0x91,
        _ => return None,
    })
}

/// A terrain conversion spreading ring by ring, one every tick. `src` 0: dark land turns green.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerrainJob {
    pub next: u32,
    pub center: Pos,
    pub ring: u8,
    pub radius: u8,
    pub src: u8,
    pub dst: u8,
    /// Whose spell it is.
    pub by: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SpellState {
    /// Crops growing faster (Maya food spell): entity → (uid, until).
    pub fast_crops: BTreeMap<Id, (u32, u32)>,
    pub terrain: Vec<TerrainJob>,
}

impl Game {
    fn magic_cfg(&self, key: &str, tribe: u8) -> Option<wusel_formats::cfg::Value> {
        let t = crate::folk::magic_name(tribe);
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

    /// Effects of the non-military spells (called by `cast_effect`); returns how much they did.
    /// `like`: the tribe of the game's files and the number of its spell that does the same.
    pub(crate) fn cast_civil_spell(&mut self, owner: u8, tribe: u8, like: (u8, u8), at: Pos, radius: i32, limit: usize) -> usize {
        if tribe == crate::military::DARK_TRIBE || !crate::folk::exists(tribe) {
            return 0;
        }
        match like {
            (_, spell::GIFT) => self.spell_gift(owner, tribe, at, radius, limit),
            (_, spell::CONVERT_GOODS) => self.spell_convert(owner, tribe, at, radius, limit),
            (0, spell::FOOD) => self.spell_more_fish(owner, at, radius, limit),
            (1, spell::FOOD) => self.spawn_game(at, radius, limit),
            (2, spell::FOOD) => self.spell_faster_crops(owner, at, radius),
            (4, spell::FOOD) => self.spell_restock_mines(owner, at, radius),
            (_, spell::TERRAIN) => self.spell_terrain(owner, tribe, at, radius),
            (0, spell::SPECIAL) => self.spell_more_resources(owner, at, radius, limit),
            (2, spell::SPECIAL) => self.spell_rain_of_stone(owner, at, radius, limit),
            _ => 0,
        }
    }

    /// The cells of a spell's area, from the target outwards, without those `owner` has to leave
    /// alone (`agreed.rs`).
    pub(crate) fn spell_cells(&self, owner: u8, at: Pos, r: i32) -> Vec<Pos> {
        let near = Spiral::get().up_to(r.clamp(0, 30) as usize);
        let cells = near.iter().map(|e| at.offset(e.dx as i32, e.dy as i32));
        cells.filter(|c| self.world.inside(*c) && !self.spared(owner, *c)).collect()
    }

    /// Gift of goods: `limit` piles drawn from the `Present*` tables, on open ground as near to
    /// the target as they fit without two piles side by side.
    fn spell_gift(&mut self, owner: u8, tribe: u8, at: Pos, r: i32, limit: usize) -> usize {
        let goods = self.magic_list("PresentGoods", tribe, &PRESENT_GOODS);
        let chances = self.magic_list("PresentChances", tribe, &PRESENT_CHANCES);
        let amounts = self.magic_list("PresentAmounts", tribe, &PRESENT_AMOUNTS);
        let rock = self.numbers().gifts_rock != 0;
        let mut piles = 0;
        for c in self.spell_cells(owner, at, r) {
            if piles >= limit {
                break;
            }
            let w = &self.world;
            let i = w.idx(c);
            let shut = flag::BLOCKED | flag::REPELLING | flag::DIG | flag::WORK;
            let open = w.flags[i] & shut == 0 && w.map_obj[i] == 0 && w.deco[i] == 0 && w.pile[i] == 0;
            let beside = |d: &(i32, i32)| {
                let n = c.offset(d.0, d.1);
                w.inside(n) && w.pile[w.idx(n)] != 0
            };
            let ground = matches!(w.ground[i] >> 4, 1 | 4 | 9) || rock && matches!(w.ground[i] >> 4, 2 | 3);
            if !open || !ground || crate::grid::DIRS.iter().any(beside) {
                continue;
            }
            let v = self.rng.modulo(chances[7].max(1) as u32) as i32;
            let k = chances.iter().position(|&c| v < c).unwrap_or(7);
            let g = goods[k];
            if g <= 0 || g as usize >= good::COUNT {
                continue;
            }
            let most = amounts[k].clamp(1, 255);
            let less = if most > 1 { self.rng.modulo(((most + 2) / 2) as u32) as i32 } else { 0 };
            let amount = (most - less).clamp(1, 8) as u8;
            if self.create_pile(c, g as u8, amount, PileRole::Anywhere, 0).is_some() {
                piles += 1;
            }
        }
        piles
    }

    /// Convert goods: whole piles of the source good in the radius, lying about or in stock,
    /// become the destination good; about `limit` units, whoever owns them. With
    /// `Tweaks::converted_beside` what was in stock lies beside the store afterwards. A balance that
    /// wants more than the original ever did means it to the unit ([`Game::spell_convert_all`]).
    fn spell_convert(&mut self, owner: u8, tribe: u8, at: Pos, r: i32, limit: usize) -> usize {
        let (src, dst) = self.converted_goods(tribe);
        if src == 0 || dst == 0 || dst as usize >= good::COUNT || src == dst {
            return 0;
        }
        if limit >= CONVERT_ALL {
            return self.spell_convert_all(owner, (src, dst), at, r, limit);
        }
        let (enough, most) = (limit.max(10) - 2, self.converted_at_most(limit as i32) as usize);
        let mut done = 0;
        for c in self.spell_cells(owner, at, r) {
            let pid = self.world.pile[self.world.idx(c)];
            let Some(p) = self.entities.pile(pid) else { continue };
            let stock = matches!(p.role, PileRole::Anywhere | PileRole::Storage | PileRole::Trade);
            let n = p.available() as usize;
            if p.good != src || !stock || n == 0 || done + n > most {
                continue;
            }
            let moves = self.tweaks.converted_beside && p.role != PileRole::Anywhere;
            if p.leaving == 0 && p.coming == 0 && !moves {
                self.entities.pile_mut(pid).unwrap().good = dst;
            } else {
                // (what carriers have been promised stays what it is)
                self.entities.pile_mut(pid).unwrap().amount -= n as u8;
                self.release_slot_if_empty(pid);
                self.drop_goods(c, dst, n as u8);
            }
            done += n;
            if done >= enough {
                break;
            }
        }
        done
    }

    /// The same for exactly `limit` units, or all there are: also a part of a pile. What was in stock
    /// lies beside the storage area afterwards, for the slots in there keep their good.
    fn spell_convert_all(&mut self, owner: u8, (src, dst): (u8, u8), at: Pos, r: i32, limit: usize) -> usize {
        let mut done = 0;
        for c in self.spell_cells(owner, at, r) {
            let pid = self.world.pile[self.world.idx(c)];
            let Some(p) = self.entities.pile(pid).filter(|p| p.good == src) else { continue };
            let (lies, stock) = (p.role == PileRole::Anywhere, matches!(p.role, PileRole::Storage | PileRole::Trade));
            let whole = p.leaving == 0 && p.coming == 0;
            // (what carriers have been promised stays what it is)
            let n = usize::from(p.available()).min(limit - done);
            if n == 0 || !lies && !stock {
                continue;
            }
            let pile = self.entities.pile_mut(pid).unwrap();
            if lies && whole && n == usize::from(pile.amount) {
                pile.good = dst;
            } else {
                pile.amount -= n as u8;
                self.release_slot_if_empty(pid);
                self.drop_goods(c, dst, n as u8);
            }
            done += n;
            if done >= limit {
                break;
            }
        }
        done
    }

    /// So many pieces at most become another good if the spell is good for `limit`.
    pub fn converted_at_most(&self, limit: i32) -> i32 {
        if limit >= CONVERT_ALL as i32 { limit } else { limit.max(8) + 2 }
    }

    /// The goods of a tribe's spell that turns one into another.
    pub fn converted_goods(&self, tribe: u8) -> (u8, u8) {
        let (src, dst) = CONVERT.get(tribe as usize).copied().unwrap_or_default();
        let key = |suffix, usual| self.magic_key(tribe, "ConvertGood", suffix, usual).clamp(0, 255) as u8;
        (key("Src", src), key("Dst", dst))
    }

    /// `<prefix><Tribe><suffix>` of `[MAGIC]`, e.g. `ConvertGoodRomanSrc`.
    fn magic_key(&self, tribe: u8, prefix: &str, suffix: &str, default: i32) -> i32 {
        let t = crate::folk::magic_name(tribe);
        self.rules()
            .config
            .int("MAGIC", &format!("{prefix}{t}{suffix}"), default)
    }

    /// Roman food spell: sea cells in the radius get 1..3 more fish until `limit` fish were added.
    fn spell_more_fish(&mut self, owner: u8, at: Pos, r: i32, limit: usize) -> usize {
        let mut added = 0;
        for c in self.spell_cells(owner, at, r) {
            let i = self.world.idx(c);
            let res = self.world.resource[i];
            let fish = (res & 15) as usize;
            if self.world.ground[i] >> 4 != 0 {
                continue;
            }
            if (res >> 4 != 0 && fish != 0) || fish == 15 {
                added = added.max(1); // (full, or something else in it)
                continue;
            }
            let bits = self.rng.modulo(4) as usize;
            let new = (fish + 1 + (bits & 1) + (bits >> 1)).min(15);
            self.world.resource[i] = new as u8;
            added += new - fish;
            if added >= limit {
                break;
            }
        }
        added
    }

    /// Maya food spell: every crop in the radius grows faster until it is ripe.
    fn spell_faster_crops(&mut self, owner: u8, at: Pos, r: i32) -> usize {
        let grows = |e: &crate::entity::Entity| {
            matches!(&e.kind, Kind::Deco(d) if crate::crops::is_crop(d.obj) && d.stage < crate::crops::STAGE_RIPE)
        };
        let near: Vec<(Id, u32)> = self
            .entities
            .iter()
            .filter(|e| e.alive && e.pos.dist(at) <= r && grows(e))
            .map(|e| (e.id, e.uid))
            .collect();
        for &(id, uid) in &near {
            self.spells.fast_crops.insert(id, (uid, u32::MAX));
        }
        let ripe = |c: &Pos| crate::crops::is_crop(self.world.deco[self.world.idx(*c)]);
        self.spell_cells(owner, at, r).iter().filter(|c| ripe(c)).count()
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
        ((normal * f + 127) / 256).max(1)
    }

    /// Whoever a spell helps that is for its owner alone, unless a number says that it helps allies, too.
    pub(crate) fn helped_by(&self, owner: u8, who: u8) -> bool {
        who == owner || self.numbers().spells_allies != 0 && who != 0 && self.alliance(who) == self.alliance(owner)
    }

    /// Trojan food spell: the own mines in the radius get the pile of the food they like best
    /// filled.
    fn spell_restock_mines(&mut self, owner: u8, at: Pos, r: i32) -> usize {
        let mines: Vec<Id> = self
            .spell_cells(owner, at, r)
            .into_iter()
            .map(|c| self.world.map_obj[self.world.idx(c)])
            .filter(|&o| {
                self.entities
                    .get(o)
                    .is_some_and(|e| self.helped_by(owner, e.owner) && e.alive)
                    && self.entities.building(o).is_some_and(|b| {
                        b.site.is_none()
                            && self
                                .building_info(self.entities.get(o).map_or(0, |e| self.tribe_of(e.owner)), b.btype)
                                .is_some_and(|i| i.house_kind == house::MINE)
                    })
            })
            .collect();
        let full = self.numbers().pile as u8;
        for &m in &mines {
            let piles = self.entities.building(m).map_or(Vec::new(), |b| b.piles.clone());
            let food = piles.into_iter().find(|&p| {
                self.entities.pile(p).is_some_and(|pl| {
                    pl.role == PileRole::Deliver && matches!(pl.good, good::BREAD | good::FISH | good::MEAT)
                })
            });
            if let Some(pl) = food.and_then(|p| self.entities.pile_mut(p)) {
                pl.amount = full.saturating_sub(pl.coming).max(pl.amount);
            }
        }
        mines.len()
    }

    /// Roman special: mountain resources in the radius grow by
    /// `amount/4 + 1..4` (max 15) until `limit` units were added.
    fn spell_more_resources(&mut self, owner: u8, at: Pos, r: i32, limit: usize) -> usize {
        let (fixed, empty) = (self.numbers().ore_fixed.max(0) as usize, self.numbers().ore_empty != 0);
        let mut added = 0;
        for c in self.spell_cells(owner, at, r) {
            let i = self.world.idx(c);
            let res = self.world.resource[i];
            let amount = (res & 15) as usize;
            if self.world.ground[i] >> 4 != 2 {
                continue;
            }
            let worked_out = amount == 0 && (!empty || res >> 4 == 0);
            if worked_out || amount == 15 {
                added = added.max(1);
                continue;
            }
            let more = if fixed > 0 { fixed } else { amount / 4 + 1 + self.rng.modulo(4) as usize };
            let new = (amount + more).min(15);
            self.world.resource[i] = res & 0xF0 | new as u8;
            added += new - amount;
            if added >= limit {
                break;
            }
        }
        added
    }

    /// Maya special: up to `limit` heaps of 8..11 stones where chance and free ground let them
    /// fall.
    fn spell_rain_of_stone(&mut self, owner: u8, at: Pos, r: i32, limit: usize) -> usize {
        let rules = self.rules();
        let sp = Spiral::get().up_to(r.clamp(0, 30) as usize);
        let [least, most] = self.numbers().stone_heap;
        let (mut tries, mut heaps) = (0, 0);
        while tries < sp.len() && heaps < limit {
            tries += 1;
            let e = sp[self.rng.modulo(sp.len() as u32) as usize];
            let c = at.offset(e.dx as i32, e.dy as i32);
            if !self.world.inside(c)
                || !matches!(self.world.ground[self.world.idx(c)] >> 4, 1 | 4 | 9)
                || self.spared(owner, c)
            {
                continue;
            }
            let n = (least + self.rng.modulo((most - least).max(0) as u32 + 1) as i32).clamp(2, 12) as u8;
            let obj = rules.names().g(&format!("OBJECT_STONEMINE1_{:02}", n - 1)).max(0) as u16;
            if obj == 0 || !self.object_fits(c, obj, 1) {
                continue;
            }
            let i = self.world.idx(c);
            self.world.deco[i] = obj;
            self.world.deco_stage[i] = 3;
            self.world.resource[i] = crate::nature::RES_STONE | n;
            self.world.deco_version += 1;
            self.mark_object(c, obj);
            tries += self.rng.modulo(8) as usize;
            heaps += 1;
        }
        heaps
    }

    /// Terrain: the first cell from the target outwards that is snow, dark land or the tribe's
    /// source ground decides what is changed. As in the original, melting snow does not count as a
    /// cast spell for a script or a computer player, and finding nothing does.
    fn spell_terrain(&mut self, owner: u8, tribe: u8, at: Pos, r: i32) -> usize {
        let (src, dst) = TERRAIN.get(tribe as usize).copied().unwrap_or_default();
        let src = self.magic_key(tribe, "Terrain", "Src", src).clamp(0, 255) as u8;
        let dst = self.magic_key(tribe, "Terrain", "Dst", dst).clamp(0, 255) as u8;
        let own = Some(((src, dst), r, 1)).filter(|_| src >> 4 != 0 && src != dst);
        let sources = self.land_sources(owner, src);
        let found = self.spell_cells(owner, at, r - 2).into_iter().find_map(|c| {
            let i = self.world.idx(c);
            match self.world.ground[i] {
                0x80 | 0x81 | 0x23 => Some((SNOW, r, 0)),
                _ if self.world.flags[i] & flag::DARK != 0 => Some(((0, 0), GREEN_RADIUS, 1)),
                g => own.filter(|_| sources.iter().any(|s| s >> 4 == g >> 4)),
            }
        });
        // (there may be something to clear away where nothing is to be changed)
        let found = found.or(own.filter(|_| self.numbers().land_cleared != 0));
        let Some(((src, dst), r, done)) = found else {
            return 1;
        };
        let next = self.tick + 1;
        self.spells.terrain.push(TerrainJob { next, center: at, ring: 0, radius: r.clamp(0, 30) as u8, src, dst, by: owner });
        done
    }

    /// Running spell effects (terrain rings), once per tick.
    pub fn spells_tick(&mut self) {
        let tick = self.tick;
        for mut j in std::mem::take(&mut self.spells.terrain) {
            if j.next <= tick {
                self.terrain_ring(&j);
                if j.ring >= j.radius {
                    continue;
                }
                j.ring += 1;
                j.next = tick + 1;
            }
            self.spells.terrain.push(j);
        }
    }

    /// The cells of ring `r` around `at` that a terrain spell of `by` may change.
    fn terrain_cells(&self, by: u8, at: Pos, r: usize) -> Vec<Pos> {
        let sp = Spiral::get();
        let ring = &sp.entries[sp.first(r)..=sp.last(r)];
        let cells = ring.iter().map(|e| at.offset(e.dx as i32, e.dy as i32));
        cells.filter(|&c| self.world.inside(c) && !self.world.near_edge(c, 3) && !self.spared(by, c)).collect()
    }

    /// The grounds that the terrain spell of `owner` changes, if its own is `src`: usually this one.
    fn land_sources(&self, owner: u8, src: u8) -> Vec<u8> {
        let vikings = crate::folk::kin(self.tribe_of(owner)) == 1;
        if self.numbers().land_cleared == 0 || !vikings || src == 0 || src == SNOW.0 {
            return vec![src];
        }
        let others = [0x40, 0x90].into_iter().filter(|s| s >> 4 != src >> 4);
        std::iter::once(src).chain(others).collect()
    }

    /// [`Numbers::land_cleared`](crate::numbers::Numbers): what grows or stands within three cells of the ring
    /// goes, but no building site's stakes and no geologist's signs; Vikings keep flowers. Paths go where
    /// desert or mud is to be.
    fn clear_land(&mut self, j: &TerrainJob, sources: &[u8]) {
        let ring = j.ring as usize;
        let rings = |wide: usize| if ring == 0 { 0..=wide } else { ring + wide..=ring + wide };
        let (to, vikings) = (j.dst >> 4, crate::folk::kin(self.tribe_of(j.by)) == 1);
        let sandy = j.src != 0 && matches!(to, 4 | 9);
        let mut grounds = vec![j.dst];
        for &src in sources {
            grounds.extend([Some(src), border(src >> 4, to), border(to, src >> 4)].into_iter().flatten());
        }
        for c in rings(3).flat_map(|r| self.terrain_cells(j.by, j.center, r)).collect::<Vec<_>>() {
            let i = self.world.idx(c);
            let (g, obj) = (self.world.ground[i], self.world.deco[i]);
            // (on dark land everything, whatever the ground)
            let here = j.src == 0 || grounds.contains(&g) || sandy && matches!(g, ground::DUSTY_PATH | ground::PAVED_PATH);
            let stays = obj == crate::build::STAKE
                || crate::specialists::is_sign(obj)
                || vikings && (crate::ids::object::FLOWER1..=crate::ids::object::FLOWER5).contains(&obj);
            if obj != 0 && here && !stays && !matches!(g >> 4, 0 | 2) {
                self.remove_object(c);
            }
        }
        if sandy {
            for c in rings(2).flat_map(|r| self.terrain_cells(j.by, j.center, r)).collect::<Vec<_>>() {
                let i = self.world.idx(c);
                if self.world.flags[i] & (flag::BUILDING | flag::DARK) == 0 {
                    self.world.clear_road(i);
                }
            }
        }
    }

    /// Flowers in the grass of the Vikings' spell, one in ten cells that have room for one.
    fn plant_flowers(&mut self, j: &TerrainJob) {
        const TAKEN: u8 = flag::BLOCKED | flag::BUILDING | flag::DIG | flag::WORK | flag::DECO;
        for c in self.terrain_cells(j.by, j.center, j.ring as usize) {
            // (the outermost ring is still the border of what comes next)
            if !ground::grass_family(self.world.ground[self.world.idx(c)]) || !self.rng.percent(10) {
                continue;
            }
            let obj = crate::ids::object::FLOWER1 + self.rng.modulo(5) as u16;
            let near = Spiral::get().up_to(2);
            let free = near.iter().map(|e| c.offset(e.dx as i32, e.dy as i32)).all(|n| {
                self.world.inside(n) && {
                    let i = self.world.idx(n);
                    self.world.deco[i] == 0 && self.world.map_obj[i] == 0 && self.world.pile[i] == 0 && self.world.flags[i] & TAKEN == 0
                }
            });
            if free {
                self.place_object(c, obj);
            }
        }
    }

    /// Change the cells of one ring, and the borders of what has been changed so far.
    fn terrain_ring(&mut self, j: &TerrainJob) {
        let sources = self.land_sources(j.by, j.src);
        let clears = self.numbers().land_cleared != 0;
        if clears {
            self.clear_land(j, &sources);
        }
        for &src in &sources {
            self.turn_ring(&TerrainJob { src, ..j.clone() });
        }
        if clears && j.src != 0 && j.src != SNOW.0 && crate::folk::kin(self.tribe_of(j.by)) == 1 {
            self.plant_flowers(j);
        }
    }

    fn turn_ring(&mut self, j: &TerrainJob) {
        let ring = j.ring as usize;
        if j.src == 0 {
            for c in self.terrain_cells(j.by, j.center, ring) {
                if self.set_land_dark(c, false) {
                    self.dark_gives_up(&[c]);
                    self.check_collapse(&[c], 0);
                }
            }
            return;
        }
        let (from, to) = (j.src >> 4, j.dst >> 4);
        let (from_edge, to_edge) = (border(from, to).unwrap_or(j.src), border(to, from).unwrap_or(j.dst));
        let mut changed = Vec::new();
        for c in self.terrain_cells(j.by, j.center, ring) {
            let i = self.world.idx(c);
            let kept = self.world.flags[i] & (flag::BUILDING | flag::DARK) != 0;
            if self.world.ground[i] >> 4 == from && !kept && self.may_turn(c, from, from_edge, to) {
                self.turn_ground(c, j.dst, &mut changed);
            }
        }
        for r in ring.saturating_sub(1)..=ring + 2 {
            for c in self.terrain_cells(j.by, j.center, r) {
                let g = self.world.ground[self.world.idx(c)];
                let near = |f: u8| {
                    let mut cells = DIRS.iter().map(|&(dx, dy)| c.offset(dx, dy)).filter(|&n| self.world.inside(n));
                    cells.any(|n| self.world.ground[self.world.idx(n)] >> 4 == f)
                };
                let new = if g == j.dst || g == to_edge {
                    if near(from) { to_edge } else { j.dst }
                } else if g == j.src && near(to) {
                    from_edge
                } else {
                    g
                };
                self.turn_ground(c, new, &mut changed);
            }
        }
        if !changed.is_empty() {
            self.world.ground_version += 1;
            if let Some(t) = self.tiling.as_mut() {
                t.update(&self.world, &changed);
            }
        }
    }

    /// Whether the ground around `c` lets it become one of family `to`: there are no pictures for
    /// desert or mud next to rock, water, paths or other kinds of grass, so a band of grass stays.
    fn may_turn(&self, c: Pos, from: u8, from_edge: u8, to: u8) -> bool {
        if to != 4 && to != 9 {
            return true;
        }
        let near = Spiral::get().up_to(2);
        near.iter().map(|e| c.offset(e.dx as i32, e.dy as i32)).filter(|&n| self.world.inside(n)).all(|n| {
            let g = self.world.ground[self.world.idx(n)];
            g == from << 4 || g == from_edge || g >> 4 == to
        })
    }

    /// Give `c` another ground, unless something stands there that it would not carry.
    fn turn_ground(&mut self, c: Pos, new: u8, changed: &mut Vec<Pos>) {
        let i = self.world.idx(c);
        let old = self.world.ground[i];
        if old == new {
            return;
        }
        let was = ground::props(old) & ground::BLOCKED != 0;
        let now = ground::props(new) & ground::BLOCKED != 0;
        if now && !was && (self.world.map_obj[i] != 0 || self.world.pile[i] != 0) {
            return;
        }
        self.world.ground[i] = new;
        self.world.forget_kept(i);
        self.world.note_ground(i);
        if now {
            self.world.flags[i] |= flag::BLOCKED;
        } else if was && self.world.deco[i] == 0 {
            self.world.flags[i] &= !flag::BLOCKED;
        }
        changed.push(c);
    }
}
