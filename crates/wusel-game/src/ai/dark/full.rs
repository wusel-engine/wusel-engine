// SPDX-License-Identifier: GPL-3.0-or-later

//! The economy of a computer player with the Dark Tribe as a tribe of its own ([`crate::dark::full`]). It wants farms
//! near its temple with slaves in all of them, gardeners who take the land around it, a fortress as a second place where
//! people are trained and something has to be beaten, and then better fighters. What is left is for more of these. They
//! guard the houses and attack like everybody else's (`mil.rs`, `seats.rs`).
//!
//! It builds no manakopters: its army goes on foot, and on an island it stays at home.

use super::super::desk::Desk;
use super::super::{PlayerAi, SQ, sq_center};
use super::{DarkAi, again_at};
use crate::dark::full::{FIGHTERS, FIRE_FARMS, UNITS};
use crate::dark::{BOWMAN, DARK_GARDENER, SHAMAN, SLAVE, SWORDSMAN, Task, bt, play};
use crate::entity::{Id, Kind};
use crate::game::{Command, Game, TICKS_PER_SECOND};
use crate::grid::{Pos, Spiral};
use crate::world::flag;
use std::collections::BTreeSet;

/// Farms it wants at the start, by level, and one more after every so many minutes, up to the most. (A person who plays
/// well has about fourteen of them after half an hour.)
const FARMS: [u32; 3] = [3, 4, 5];
const MORE_EVERY: u32 = 3;
const FARMS_MOST: [u32; 3] = [6, 11, 16];
/// Dark land in cells one farm needs, with the way around it.
const LAND_PER_FARM: u32 = 200;
/// So far apart they stand: there is room for some mushrooms.
const APART: i32 = 9;
/// So many houses rise at the same time: there are no slaves for more.
const SITES: usize = 3;
/// Gardeners: one, and one more for every two farms, up to so many.
const GARDENERS: [u32; 3] = [3, 6, 9];
/// Slaves beside those of the farms: they build, and not so many that the temple takes them.
const SPARE: [u32; 3] = [2, 4, 5];
const SLAVES_AT_ONCE: u32 = 5;
/// The fortress comes with so many farms, and so far from the temple: near enough for its farms, and too far to fall with it.
const SECOND_SEAT: u32 = 5;
const SEAT_FROM: usize = 28;
const SEAT_TO: usize = 60;
/// So many fighters of a kind are worth their second and third level.
const LEARNS: [[u32; 2]; 3] = [[40, 120], [25, 80], [15, 45]];
/// Fighters it has at most.
const ARMY: [u32; 3] = [80, 200, 400];
/// Shamans go with an army of so many, and two of them are enough.
const SHAMANS_WITH: u32 = 25;
const SHAMANS: u32 = 2;
/// So many cells are tried for a house.
const TRIES: usize = 1500;
/// Enemies this near to one of its houses or a place are a danger; a gardener who comes to make its land green further away,
/// too, and from towers its own gardeners stay as far away.
const DANGER: i32 = 18;
const COMES: i32 = 24;

/// What it does next with the purse for what lasts.
enum Wish {
    House(u16),
    Gardener,
    /// The next level for the fighters of this kind.
    Level(usize),
}

impl DarkAi {
    pub(super) fn reign(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi, level: usize) {
        let (mana, total) = {
            let p = &g.players[usize::from(player) - 1];
            (p.mana, p.mana_total)
        };
        let wish = self.wants(g, player, pa, level);
        self.share_out(pa, (mana, total), Self::beset(g, player), wish.is_some());
        let c = &pa.census;
        let now = g.dark_player_ref(player).map(|p| p.orders).unwrap_or_default();
        let price = |slot: usize| g.dark_unit_price(player, UNITS[slot]).map_or(u32::MAX, |p| p.0.max(1));
        let slot_of = |stype: u16| UNITS.iter().position(|&u| u == stype).unwrap_or(0);
        let (slave, gardener, shaman) = (slot_of(SLAVE), slot_of(DARK_GARDENER), slot_of(SHAMAN));
        let mut orders = [0u32; UNITS.len()];
        // mana for what is ordered and not begun yet
        let mut kept = 0u32;

        // a farm without slaves makes nothing: they come first
        let needed = c.count(bt::MUSHROOM_FARM) as u32 * play::FARM_SLAVES as u32 + SPARE[level];
        orders[slave] = needed.saturating_sub(c.settlers(SLAVE)).min(SLAVES_AT_ONCE).min(mana / price(slave));
        kept += orders[slave] * price(slave);
        let new = orders[slave].saturating_sub(now[slave].into());
        self.purse = self.purse.saturating_sub(new * price(slave));

        // (somebody ordered stays ordered until he is begun)
        if now[gardener] > 0 {
            orders[gardener] = 1;
            kept = kept.saturating_add(price(gardener));
        }
        let mut done = Vec::new();
        if let Some((wish, price)) = wish.filter(|w| self.purse >= w.1 && mana >= w.1.saturating_add(kept)) {
            let paid = match wish {
                Wish::Gardener => {
                    orders[gardener] = 1;
                    true
                }
                Wish::Level(kind) => {
                    done.push(Command::DarkUpgrade { player, slot: kind as u8 });
                    true
                }
                Wish::House(btype) => {
                    let at = if btype == bt::FORTRESS { Self::fortress_place(g, player, pa) } else { Self::farm_place(g, player, pa) };
                    if let Some(at) = at {
                        done.push(Command::Build { player, btype, at });
                    } else {
                        self.no_place.insert(btype, again_at(g));
                    }
                    at.is_some()
                }
            };
            if paid {
                self.purse -= price;
                kept += price;
            }
        }

        // the rest is the army's
        let mut left = mana.saturating_sub(self.purse.saturating_add(kept));
        let (mut swords, mut bows) = (c.settlers(SWORDSMAN), c.settlers(BOWMAN));
        let wants_shaman = level > 0 && swords + bows > SHAMANS_WITH && c.settlers(SHAMAN) < SHAMANS;
        if now[shaman] > 0 || wants_shaman && left >= price(shaman) {
            orders[shaman] = 1;
            left = left.saturating_sub(price(shaman));
        }
        let limit = g.ai_soldier_limit(player).map_or(ARMY[level], |most| most as u32);
        for _ in 0..FIGHTERS.len() * g.dark_seats(player).len() {
            // (three swordsmen to two bowmen)
            let slot = slot_of(if bows * 3 < swords * 2 { BOWMAN } else { SWORDSMAN });
            if swords + bows >= limit || left < price(slot) {
                break;
            }
            left -= price(slot);
            orders[slot] += 1;
            if UNITS[slot] == BOWMAN { bows += 1 } else { swords += 1 }
        }
        let changed = (0..UNITS.len()).filter(|&slot| u32::from(now[slot]) != orders[slot]);
        done.extend(changed.map(|slot| Command::DarkTempleOrder { player, slot: slot as u8, count: orders[slot] as u8 }));
        done.into_iter().for_each(|o| g.ai_cmd(player, o));
        if g.tick >= self.shamans {
            self.shamans = g.tick + 20 * TICKS_PER_SECOND;
            Self::lead_shamans(g, player);
            Self::lead_gardeners(g, player);
        }
    }

    /// Somebody comes near one of its houses who could bring it down: soldiers, or a gardener.
    fn beset(g: &Game, player: u8) -> bool {
        let gardeners: Vec<Pos> = g.ai_gardeners_out().filter(|u| g.at_war(player, u.1)).map(|u| u.0).collect();
        g.dark_houses(player).iter().any(|h| gardeners.iter().any(|c| c.dist(h.2) <= COMES) || g.enemy_fighter_within(h.2, player, DANGER))
    }

    /// What it saves up for, and what that costs.
    fn wants(&self, g: &Game, player: u8, pa: &PlayerAi, level: usize) -> Option<(Wish, u32)> {
        let c = &pa.census;
        let farms = c.count(bt::MUSHROOM_FARM) as u32;
        let land = g.dark_player_ref(player).map_or(0, |p| p.land);
        let by_now = FARMS[level] + g.tick / (60 * TICKS_PER_SECOND * MORE_EVERY);
        let most = by_now.min(FARMS_MOST[level]).min(land / LAND_PER_FARM).max(1);
        let manned = c.settlers(SLAVE) + play::FARM_SLAVES as u32 >= farms * play::FARM_SLAVES as u32;
        let may_build = |btype: u16| manned && c.sites() < SITES && self.can(g, btype);
        let house = |btype: u16| Some((Wish::House(btype), g.dark_price(player, btype)));
        let more_farms = farms < most && may_build(bt::MUSHROOM_FARM);
        if more_farms && farms < FARMS[0] {
            return house(bt::MUSHROOM_FARM);
        }
        let slot = UNITS.iter().position(|&u| u == DARK_GARDENER)?;
        let coming = g.dark_seats(player).iter().filter(|s| g.dark_training(s.0, slot).is_some()).count() as u32;
        if c.settlers(DARK_GARDENER) + coming < GARDENERS[level].min(1 + farms / 2) {
            return Some((Wish::Gardener, g.dark_unit_price(player, DARK_GARDENER)?.0));
        }
        if farms >= SECOND_SEAT && !g.dark_has(player, bt::FORTRESS) && may_build(bt::FORTRESS) {
            return house(bt::FORTRESS);
        }
        if more_farms {
            return house(bt::MUSHROOM_FARM);
        }
        (0..FIGHTERS.len()).find_map(|kind| {
            let has = usize::from(g.dark_level(player, FIGHTERS[kind]));
            let worth_it = LEARNS[level].get(has - 1).is_some_and(|&n| c.settlers(FIGHTERS[kind]) >= n);
            Some((Wish::Level(kind), g.dark_upgrade_price(player, kind).filter(|_| worth_it)?))
        })
    }

    // ---------------------------------------------------------- places

    /// His own dark land with nothing on it but trees, where his people can go.
    fn is_open(g: &Game, player: u8, c: Pos, sector: u32) -> bool {
        g.world.inside(c) && {
            let i = g.world.idx(c);
            let flags = g.world.flags[i];
            g.world.owner[i] == player
                && flags & flag::DARK != 0
                && (flags & flag::PLACEMENT & !flag::DARK == 0 || g.dark_swallows(i))
                && matches!(g.tiling().sector(&g.world, c), s if s == 0 || s == sector)
        }
    }

    fn sector_of(g: &Game, seat: Id) -> u32 {
        g.ai_before(seat).map_or(0, |c| g.tiling().sector(&g.world, c))
    }

    /// The nearest place to temple or fortress: there its slaves have a short way, and it feeds the fire.
    fn farm_place(g: &Game, player: u8, pa: &PlayerAi) -> Option<Pos> {
        let farms: Vec<Pos> = pa.census.buildings.iter().filter(|b| b.btype == bt::MUSHROOM_FARM).map(|b| b.pos).collect();
        let near = |&(seat, _, at): &(Id, u16, Pos)| {
            let sector = Self::sector_of(g, seat);
            let around = Spiral::get().up_to(FIRE_FARMS as usize).iter().map(|e| at.offset(e.dx.into(), e.dy.into()));
            let open = around.filter(|&c| Self::is_open(g, player, c, sector) && farms.iter().all(|f| f.dist(c) >= APART));
            let place = open.take(TRIES).find(|&c| g.check_build(player, bt::MUSHROOM_FARM, c).is_some())?;
            Some((place.dist(at), place.y, place.x))
        };
        let best = g.dark_seats(player).iter().filter_map(near).min();
        best.map(|(_, y, x)| Pos::new(x, y)).filter(|&c| !g.enemy_fighter_within(c, player, DANGER))
    }

    fn fortress_place(g: &Game, player: u8, pa: &PlayerAi) -> Option<Pos> {
        let (temple, at) = pa.census.buildings.iter().find(|b| b.btype == bt::DARK_TEMPLE).map(|b| (b.id, b.pos))?;
        let sector = Self::sector_of(g, temple);
        let all = Spiral::get();
        let around = all.up_to(SEAT_TO)[all.first(SEAT_FROM)..].iter().step_by(2).map(|e| at.offset(e.dx.into(), e.dy.into()));
        let mut open = around.filter(|&c| Self::is_open(g, player, c, sector)).take(TRIES);
        open.find(|&c| g.check_build(player, bt::FORTRESS, c).is_some() && !g.enemy_fighter_within(c, player, DANGER))
    }

    // ---------------------------------------------------------- gardeners

    /// Gardeners look for work themselves, but not far. Whoever finds none goes where land is free beside what is dark
    /// already. (Who is at an enemy's is there with the army.)
    fn lead_gardeners(g: &mut Desk, player: u8) {
        let all = g.entities.of(player).filter(|e| e.alive && e.owner == player);
        let idle = all.filter(|e| {
            matches!(&e.kind, Kind::Settler(s) if s.stype == DARK_GARDENER && s.visible)
                && g.dark.workers.get(&e.id).is_some_and(|w| w.uid == e.uid && w.task == Task::Search)
        });
        let idle: Vec<(Id, Pos)> = idle.map(|e| (e.id, e.pos)).collect();
        let mut taken: Vec<Pos> = Vec::new();
        for (id, at) in idle {
            let circle = g.dark_circle(id);
            let abroad = circle.is_some_and(|c| g.enemies(player, g.world.owner_at(c.0)));
            if abroad || g.dark_garden(player, at, circle).is_some() {
                continue;
            }
            if let Some(to) = Self::next_land(g, player, at, &taken) {
                taken.push(to);
                g.ai_cmd(player, Command::DarkWork { player, ids: vec![id], at: to });
            }
        }
    }

    /// The nearest land that can become his, beside what he has: of each square of the map there some points are looked at.
    fn next_land(g: &Game, player: u8, from: Pos, taken: &[Pos]) -> Option<Pos> {
        const POINTS: [(i32, i32); 5] = [(0, 0), (-4, -4), (4, -4), (-4, 4), (4, 4)];
        let sector = g.tiling().sector(&g.world, from);
        let mut squares: BTreeSet<(i32, i32)> = BTreeSet::new();
        for &(x, y) in g.ai.res.owned(player) {
            squares.extend((0..9).map(|k| (x + k % 3 - 1, y + k / 3 - 1)));
        }
        let towers = g.mil.towers.keys().filter_map(|&t| g.entities.get(t)).filter(|e| e.alive && g.enemies(player, e.owner));
        let towers: Vec<Pos> = towers.map(|e| e.pos).collect();
        let fits = |c: Pos| {
            g.world.inside(c)
                && g.tiling().sector(&g.world, c) == sector
                && g.dark_could(player, c)
                && taken.iter().all(|t| t.dist(c) > SQ)
                && towers.iter().all(|t| t.dist(c) > COMES)
        };
        let points = squares.iter().flat_map(|&(x, y)| POINTS.map(|d| sq_center(x, y).offset(d.0, d.1)));
        let mut free: Vec<(i32, i32, i32)> = points.filter(|&c| fits(c)).map(|c| (c.dist(from), c.y, c.x)).collect();
        free.sort_unstable();
        free.into_iter().map(|(_, y, x)| Pos::new(x, y)).find(|&c| !g.enemy_fighter_within(c, player, DANGER))
    }
}
