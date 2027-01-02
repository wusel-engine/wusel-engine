//! The economy of a computer player with the Dark Tribe ([`crate::dark::play`]):
//! what it does with its mana. Its soldiers are led like everybody else's
//! (`mil.rs`).
//!
//! What comes in is split between two purses, one for buildings and
//! gardeners, one for the army; how, depends on what there is still to build
//! and on the enemies at the towers.

use super::desk::Desk;
use super::{PlayerAi, VARS, var};
use crate::dark::{BOWMAN, DARK_GARDENER, ORDER_SLOTS, SHAMAN, SLAVE, SWORDSMAN, play, set};
use crate::entity::{Id, Kind};
use crate::game::{Command, Game, TICKS_PER_SECOND};
use crate::grid::Pos;
use crate::world::flag;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod full;

/// Ticks between two decisions at levels 1, 2, 3.
const PERIOD: [u32; 3] = [70, 28, 28];
/// Farms it has at most: at the start, more with every hour, and in the end.
/// (The other tribes' computers have few soldiers in the first hour, and their
/// armies stop growing after the second; with more farms than this it would
/// overrun them.)
const FARMS: [u32; 3] = [3, 5, 6];
const FARMS_PER_HOUR: u32 = 2;
const FARMS_MOST: [u32; 3] = [6, 8, 10];
/// Dark land in cells one farm needs.
const LAND_PER_FARM: u32 = 230;
/// Farms stand at least this far apart, and at most this far from the next
/// temple or fortress.
const FARM_APART: i32 = 11;
const FARM_AWAY: i32 = 46;
/// Free dark cells around it: at least, and as many as it can wish for.
const ROOM: usize = 50;
const MUCH_ROOM: usize = 150;
/// Temples and fortresses stand at least this far apart.
const SEAT_APART: i32 = 40;
/// A kind of building nothing was found for is not looked for again for this
/// long.
const NO_PLACE: u32 = 40 * TICKS_PER_SECOND;
/// Percent of the income for buildings: while there is something to build,
/// with enemies at a tower.
const SHARE: u32 = 62;
const SHARE_ALARM: u32 = 15;
/// New land in cells a tower has to bring.
const GAIN: u32 = 260;

/// It has its soldiers earlier than others, but only of the first level: its
/// computers let the others grow for so many minutes more and want so many
/// percent of the usual superiority.
const DELAY: i32 = 10;
const SUPERIORITY: i32 = 130;

pub(super) fn patience(pa: &mut PlayerAi) {
    let mut set = |k: usize, f: &dyn Fn(i32) -> i32| {
        let usual = VARS[k].3;
        // (a map's script may have set it, or this has been done)
        if pa.vars[k] == usual {
            pa.vars[k] = usual.map(f);
        }
    };
    set(var::ATTACK_DELAY, &|v| v + DELAY);
    for k in [var::ATTACK_THRESHOLD_PARTIAL, var::ATTACK_THRESHOLD_TOTAL] {
        set(k, &|v| v * SUPERIORITY / 100);
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DarkAi {
    next: u32,
    /// The purse for buildings, and the income counted so far.
    purse: u32,
    income: u32,
    /// Kinds of buildings without a place, until when.
    no_place: BTreeMap<u16, u32>,
    /// Shamans get orders again.
    shamans: u32,
}

impl DarkAi {
    pub(super) fn new(g: &Game, player: u8) -> Self {
        let p = &g.players[usize::from(player) - 1];
        DarkAi { next: g.tick + 14 + u32::from(player), purse: p.mana, income: p.mana_total, ..Self::default() }
    }

    pub(super) fn execute(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        if g.tick < self.next {
            return;
        }
        let level = usize::from(pa.level.clamp(1, 3)) - 1;
        self.next = g.tick + PERIOD[level];
        if g.dark_full(player) {
            return self.reign(g, player, pa, level);
        }
        let (mana, total) = {
            let p = &g.players[usize::from(player) - 1];
            (p.mana, p.mana_total)
        };
        let alarm = self.alarm(g, player);
        let wish = self.wish(g, player, pa, level);
        self.share_out(pa, (mana, total), alarm, wish.is_some());
        if let Some((btype, price)) = wish
            && self.purse >= price
            && mana >= price
        {
            match self.place(g, player, pa, btype) {
                Some(at) => {
                    g.ai_cmd(player, Command::Build { player, btype, at });
                    self.purse -= price;
                }
                None => {
                    self.no_place.insert(btype, again_at(g));
                }
            }
        }
        self.recruit(g, player, pa, level, mana - self.purse);
        if g.tick >= self.shamans {
            self.shamans = g.tick + 20 * TICKS_PER_SECOND;
            Self::lead_shamans(g, player);
        }
    }

    /// What has come in goes into the two purses.
    fn share_out(&mut self, pa: &PlayerAi, (mana, total): (u32, u32), alarm: bool, wishes: bool) {
        let share = if alarm {
            SHARE_ALARM
        } else if wishes {
            // (whoever steers it says how much is for the army)
            let army = (100 - SHARE) * pa.dial(super::steer::dial::WAR_GOODS).unwrap_or(100) as u32 / 100;
            100 - army.min(100 - SHARE_ALARM)
        } else {
            0
        };
        self.purse += total.saturating_sub(self.income) * share / 100;
        self.income = total;
        if !wishes {
            // nothing to build: the army has it
            self.purse = 0;
        }
        self.purse = self.purse.min(mana);
    }

    /// Enemies near one of the towers.
    fn alarm(&self, g: &Game, player: u8) -> bool {
        g.dark_houses(player).iter().any(|&(_, btype, at)| {
            matches!(btype, set::TOWER | set::FORTRESS | set::TEMPLE) && g.enemy_fighter_within(at, player, 18)
        })
    }

    fn can(&self, g: &Game, btype: u16) -> bool {
        self.no_place.get(&btype).is_none_or(|&t| t <= g.tick)
    }

    /// The next building and its price.
    fn wish(&self, g: &Game, player: u8, pa: &PlayerAi, level: usize) -> Option<(u16, u32)> {
        let c = &pa.census;
        let (farms, sites) = (c.count(set::FARM) as u32, c.sites() as u32);
        let slaves = c.settlers(SLAVE);
        let land = g.dark_player_ref(player).map_or(0, |p| p.land);
        let coming: u32 = c
            .buildings
            .iter()
            .filter(|b| b.btype == set::CAMP)
            .map(|b| g.entities.building(b.id).map_or(0, |x| if b.built { u32::from(x.to_release) } else { 8 }))
            .sum();
        let towers = (c.count(set::TOWER) + c.count(set::FORTRESS) + c.count(set::TEMPLE)) as u32;
        let seats = (c.count(set::TEMPLE) + c.count(set::FORTRESS)) as u32;
        let price = |t: u16| set::house(t).map(|h| (t, h.mana));
        let new_tower = !c.buildings.iter().any(|b| !b.built && crate::military::bt::is_tower(b.btype));
        let more = FARMS_PER_HOUR * (g.tick / (60 * TICKS_PER_SECOND)) / 60;
        let farms_max = (FARMS[level] + more).min(FARMS_MOST[level]).min(2 + land / LAND_PER_FARM);
        if farms < 2 && self.can(g, set::FARM) {
            return price(set::FARM);
        }
        if sites >= 3 {
            return None;
        }
        // (until then a tower does their work)
        if seats == 0
            && farms >= 3
            && let Some(t) = [set::TEMPLE, set::FORTRESS].into_iter().find(|&t| self.can(g, t))
        {
            return price(t);
        }
        if farms >= 2 && slaves + coming + 3 < farms * play::FARM_SLAVES as u32 && self.can(g, set::CAMP) {
            return price(set::CAMP);
        }
        // land and farms in turn
        let behind = farms < farms_max && self.can(g, set::FARM);
        if behind && farms < 2 + towers * 2 {
            return price(set::FARM);
        }
        if new_tower {
            if seats * 4 < towers && self.can(g, set::FORTRESS) {
                return price(set::FORTRESS);
            }
            if self.can(g, set::TOWER) {
                return price(set::TOWER);
            }
        }
        if behind { price(set::FARM) } else { None }
    }

    // ---------------------------------------------------------- places

    fn place(&self, g: &Game, player: u8, pa: &PlayerAi, btype: u16) -> Option<Pos> {
        match btype {
            set::TOWER => self.place_tower(g, player, pa, btype),
            set::FORTRESS | set::TEMPLE => {
                self.place_seat(g, player, pa, btype).or_else(|| self.place_tower(g, player, pa, btype))
            }
            _ => self.place_near(g, player, pa, btype),
        }
    }

    /// The nearest place to a temple or fortress, farms apart from each other.
    fn place_near(&self, g: &Game, player: u8, pa: &PlayerAi, btype: u16) -> Option<Pos> {
        let all = |t: u16| pa.census.buildings.iter().filter(move |b| b.btype == t).map(|b| b.pos);
        let farms: Vec<Pos> = all(set::FARM).collect();
        let mut seats: Vec<Pos> = all(set::TEMPLE).chain(all(set::FORTRESS)).collect();
        if seats.is_empty() {
            seats.extend(g.dark_seats(player).into_iter().map(|s| s.2));
        }
        let mut spots: Vec<(i32, i32, i32)> = Vec::new();
        for s in &seats {
            for y in (-FARM_AWAY..=FARM_AWAY).step_by(2) {
                for x in (-FARM_AWAY..=FARM_AWAY).step_by(2) {
                    let c = s.offset(x, y);
                    let d = c.dist(*s);
                    if d > FARM_AWAY || !g.world.inside(c) {
                        continue;
                    }
                    let i = g.world.idx(c);
                    if g.world.owner[i] != player || g.world.flags[i] & flag::DARK == 0 {
                        continue;
                    }
                    let near = farms.iter().map(|f| f.dist(c)).min().unwrap_or(99);
                    if btype == set::FARM && near < FARM_APART {
                        continue;
                    }
                    // a camp stays out of the way of the farms' mushrooms
                    let bad = if btype == set::CAMP { (8 - near).max(0) * 3 } else { 0 };
                    spots.push((d + bad, c.y, c.x));
                }
            }
        }
        spots.sort_unstable();
        spots.dedup();
        let mut places = spots
            .into_iter()
            .map(|(_, y, x)| Pos::new(x, y))
            .filter(|&c| {
                let i = g.world.idx(c);
                g.world.flags[i] & flag::PLACEMENT & !flag::DARK == 0 || g.dark_swallows(i)
            })
            .take(600)
            .filter(|&c| g.check_build(player, btype, c).is_some());
        if btype != set::FARM {
            return places.next();
        }
        // much room for mushrooms, or else the most there is
        let mut best: Option<(usize, Pos)> = None;
        for c in places {
            let n = g.mushroom_room(player, c, true);
            if n >= MUCH_ROOM {
                return Some(c);
            }
            if n >= ROOM && best.is_none_or(|b| n > b.0) {
                best = Some((n, c));
            }
        }
        best.map(|b| b.1)
    }

    /// A temple or fortress somewhere in the own land far from the others, so
    /// that farms around it have a short way.
    fn place_seat(&self, g: &Game, player: u8, pa: &PlayerAi, btype: u16) -> Option<Pos> {
        let towers: Vec<(Pos, bool)> = pa
            .census
            .buildings
            .iter()
            .filter(|b| crate::military::bt::is_tower(b.btype))
            .map(|b| (b.pos, b.btype != set::TOWER))
            .collect();
        let home = g.tiling().sector(&g.world, g.free_cell_near(pa.base)?);
        let mut spots: Vec<(i32, i32, i32)> = Vec::new();
        for &(t, _) in &towers {
            for y in (-24..=24).step_by(6) {
                for x in (-24..=24).step_by(6) {
                    let c = t.offset(x, y);
                    if !g.world.inside(c) || g.world.owner[g.world.idx(c)] != player || g.tiling().sector(&g.world, c) != home {
                        continue;
                    }
                    if towers.iter().all(|&(t, seat)| !seat || t.dist(c) >= SEAT_APART) {
                        spots.push((c.dist(pa.base), c.y, c.x));
                    }
                }
            }
        }
        spots.sort_unstable();
        spots.dedup();
        spots.into_iter().take(300).map(|(_, y, x)| Pos::new(x, y)).find(|&c| g.check_build(player, btype, c).is_some())
    }

    /// The place at the border that brings most new land, towards the
    /// nearest enemy when there are several.
    fn place_tower(&self, g: &Game, player: u8, pa: &PlayerAi, btype: u16) -> Option<Pos> {
        let towers: Vec<Pos> = pa
            .census
            .buildings
            .iter()
            .filter(|b| crate::military::bt::is_tower(b.btype))
            .map(|b| b.pos)
            .collect();
        let enemy = (0..g.players.len())
            .filter(|&i| g.enemies(player, i as u8 + 1) && !g.defeated(i as u8 + 1))
            .map(|i| g.players[i].start)
            .min_by_key(|s| s.dist(pa.base));
        let (x0, x1) = (towers.iter().map(|t| t.x).min()? - 40, towers.iter().map(|t| t.x).max()? + 40);
        let (y0, y1) = (towers.iter().map(|t| t.y).min()? - 40, towers.iter().map(|t| t.y).max()? + 40);
        let home = g.tiling().sector(&g.world, g.free_cell_near(pa.base)?);
        let mut spots: Vec<(i64, i32, i32)> = Vec::new();
        for y in (y0..=y1).step_by(4) {
            for x in (x0..=x1).step_by(4) {
                let c = Pos::new(x, y);
                if !g.world.inside(c) || g.world.near_edge(c, 16) || g.world.owner[g.world.idx(c)] != player {
                    continue;
                }
                let near = towers.iter().map(|t| t.dist(c)).min().unwrap_or(0);
                if near < 16 || g.tiling().sector(&g.world, c) != home {
                    continue;
                }
                let gain = new_land(g, c);
                if gain < GAIN {
                    continue;
                }
                let way = enemy.map_or(0, |e| i64::from(e.dist(c)));
                spots.push((way * 4 - i64::from(gain), y, x));
            }
        }
        spots.sort_unstable();
        spots.into_iter().take(160).find_map(|(_, y, x)| {
            crate::grid::Spiral::get()
                .up_to(3)
                .iter()
                .step_by(3)
                .map(|e| Pos::new(x + i32::from(e.dx), y + i32::from(e.dy)))
                .find(|&c| g.check_build(player, btype, c).is_some())
        })
    }

    // ---------------------------------------------------------- people

    /// What temple and fortresses shall make next, for `mana`.
    fn recruit(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi, level: usize, mana: u32) {
        let c = &pa.census;
        let towers = (c.built(set::TOWER) + c.built(set::FORTRESS) + c.built(set::TEMPLE)) as u32;
        let (swords, bows) = (c.settlers(SWORDSMAN), c.settlers(BOWMAN));
        let price = |t: u16| play::unit_price(t).map_or(u32::MAX, |p| p.0);
        let mut left = mana;
        let mut want: BTreeMap<u16, u8> = BTreeMap::new();
        let mut buy = |t: u16, n: u32| {
            let n = n.min(left / price(t));
            left -= n * price(t);
            want.insert(t, n.min(20) as u8);
        };
        let gardeners = (1 + towers / 2).min([3, 6, 8][level]);
        if c.built(set::FARM) >= 2 {
            buy(DARK_GARDENER, gardeners.saturating_sub(c.settlers(DARK_GARDENER)).min(1));
        }
        if level > 0 && c.built(set::FORTRESS) > 0 && swords + bows > 25 {
            buy(SHAMAN, 2u32.saturating_sub(c.settlers(SHAMAN)).min(1));
        }
        // three swordsmen to two bowmen, as many as there are places to make them
        let limit = g.ai_soldier_limit(player).map_or([120, 400, 900][level], |most| most as u32);
        let hands = ((c.built(set::TEMPLE) + c.built(set::FORTRESS)) as u32).max(1);
        for _ in 0..hands {
            if swords + bows >= limit {
                break;
            }
            if bows * 3 < swords * 2 {
                buy(BOWMAN, 1);
            } else {
                buy(SWORDSMAN, 1);
            }
        }
        let now = g.dark_player_ref(player).map(|p| p.orders).unwrap_or_default();
        for (slot, stype) in ORDER_SLOTS.into_iter().enumerate() {
            let Some(&count) = want.get(&stype) else { continue };
            if now[slot] != count {
                g.ai_cmd(player, Command::DarkTempleOrder { player, slot: slot as u8, count });
            }
        }
    }

    /// Shamans wait at the edge of enemy land, where they find people by
    /// themselves, and come home for new strength.
    fn lead_shamans(g: &mut Desk, player: u8) {
        let own: Vec<(Id, Pos)> = g
            .entities
            .of(player)
            .filter(|e| e.alive && e.owner == player)
            .filter(|e| matches!(&e.kind, Kind::Settler(s) if s.stype == SHAMAN && s.visible))
            .map(|e| (e.id, e.pos))
            .collect();
        for (id, at) in own {
            let tired = g.shaman_mana(id).is_some_and(|m| m < 20);
            let to = if tired {
                g.dark_seat_near(player, at).and_then(|s| g.exit_cell(s))
            } else {
                crate::grid::Spiral::get()
                    .up_to(60)
                    .iter()
                    .step_by(5)
                    .map(|e| at.offset(e.dx.into(), e.dy.into()))
                    .find(|&c| {
                        g.world.inside(c) && {
                            let o = g.world.owner[g.world.idx(c)];
                            o != 0 && g.enemies(player, o) && g.world.free(c)
                        }
                    })
            };
            if let Some(to) = to
                && to.dist(at) > 6
            {
                g.ai_cmd(player, Command::MoveUnits { player, ids: vec![id], to, flags: 0 });
            }
        }
    }
}

/// Until when it does not look again for a place it has not found.
fn again_at(g: &Game) -> u32 {
    g.tick + NO_PLACE
}

/// Land without an owner a small tower would bring, in cells (estimated).
fn new_land(g: &Game, at: Pos) -> u32 {
    const STEP: usize = 6;
    let r = g.numbers().territory[0];
    let mut n = 0;
    for y in (-r..=r).step_by(STEP) {
        for x in (-r..=r).step_by(STEP) {
            let c = at.offset(x, y);
            if c.dist(at) <= r && g.is_land_cell(c) && g.world.owner[g.world.idx(c)] == 0 {
                n += (STEP * STEP) as u32;
            }
        }
    }
    n
}
