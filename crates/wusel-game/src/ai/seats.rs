// SPDX-License-Identifier: GPL-3.0-or-later

//! A Dark Tribe as the enemy ([`crate::dark::full`]): it has no towers anybody could take, its temple and its fortress
//! fall only to gardeners, and as long as mushroom farms stand near them they throw fire. So an army goes for the farms
//! first, and while it holds the place the gardeners of its player turn the land around the house green. The fire burns
//! soldiers on dark land, but no gardeners: where it reaches they make a green way to the house, and the army comes after
//! them.
//!
//! Without such a player in the match nothing of this does anything.

use super::PlayerAi;
use super::desk::Desk;
use super::eco::EcoAi;
use super::mil::{MilAi, PREPARES, sk, weight};
use crate::dark::full::FIRE_FARMS;
use crate::dark::{DARK_GARDENER, bt};
use crate::entity::{Entity, Id, Kind};
use crate::game::{Command, Game};
use crate::grid::{Pos, Spiral};
use crate::ids::good;
use crate::specialists::{GARDENER, Phase};

/// Gardeners it calls against a Dark Tribe, by level: one works for a minute at a farm, and some never arrive.
const CALLED: [usize; 3] = [2, 4, 6];
/// It calls them when it has so many soldiers: before, the shovels are the diggers'.
const ARMY: i32 = 10;
/// They come to an army that is this near to what is to fall, and stay there.
const NEAR: i32 = 14;
/// Dark land this near to its towers they turn green without an army, if no enemy's soldier is this near to it,
const AT_HOME: usize = 24;
const SAFE: i32 = 20;
/// and no temple or fortress with its fire.
const FIRE_REACH: i32 = 26;
/// An army needs so much green land around the place it waits at, and goes on by so many cells when there is more.
const ROOM: usize = 5;
const ONWARD: i32 = 4;
/// So much of the strength of a castle without soldiers a temple has without fire, and with each farm that feeds it, up to
/// so many.
const SEAT: i64 = 4;
const FIRE: i64 = 6;
const MOST_FIRE: usize = 4;
/// So much counts a gardener for those he comes to: as many soldiers go there as against one of the second level.
const COMES: i32 = 2;

/// What a soldier is worth in a fight, with what all fighters of his Dark Tribe have learned.
pub(super) fn worth(g: &Game, owner: u8, stype: u16) -> i32 {
    weight(stype) + i32::from(g.dark_level(owner, stype)) - 1
}

impl Game {
    /// In front of a house of the Dark Tribe, whoever stands there.
    pub(super) fn ai_before(&self, house: Id) -> Option<Pos> {
        let door = self.door_of(house)?;
        Spiral::get().up_to(8).iter().map(|e| door.offset(e.dx.into(), e.dy.into())).find(|&c| !self.world.blocked(c))
    }

    /// The house an army of `player` goes for when `seat` is to fall: first the farms that feed its fire, those nearest to
    /// him before the others, in the end itself.
    pub(super) fn ai_falls_next(&self, player: u8, seat: Id) -> Id {
        let Some((owner, at)) = self.entities.get(seat).map(|e| (e.owner, e.pos)) else { return seat };
        let start = self.players.get(usize::from(player).wrapping_sub(1)).map_or(at, |p| p.start);
        let land = |id: Id| self.ai_before(id).map(|c| self.tiling().sector(&self.world, c));
        let here = land(seat);
        let farms = self.dark_buildings_of(owner, &[bt::MUSHROOM_FARM]).into_iter().filter_map(|f| Some((f, self.entities.get(f)?.pos)));
        let feeds = farms.filter(|&(f, p)| p.dist(at) <= FIRE_FARMS && land(f) == here);
        feeds.min_by_key(|&(f, p)| (p.dist(start), f)).map_or(seat, |f| f.0)
    }

    /// Gardeners on their way or at work, who count for the enemies they come to.
    pub(super) fn ai_gardeners_out(&self) -> impl Iterator<Item = (Pos, u8, i32, u16)> + '_ {
        let all = if self.any_dark_full() { Some(self.specialists.units.iter()) } else { None };
        all.into_iter().flatten().filter_map(move |(&id, s)| {
            let e = self.entities.get(id).filter(|e| e.alive && e.uid == s.uid)?;
            matches!(&e.kind, Kind::Settler(s) if s.stype == GARDENER).then_some((e.pos, e.owner, COMES, GARDENER))
        })
    }
}

impl MilAi {
    /// Temples and fortresses of enemies it can go for, by number: only with gardeners, or it would stand there for nothing.
    pub(super) fn enemy_seats(g: &Game, player: u8, pa: &PlayerAi) -> Vec<(Id, u32)> {
        let mut seats = g.dark_strongholds();
        if !seats.is_empty() {
            let who = if g.dark_full(player) { DARK_GARDENER } else { GARDENER };
            let can = pa.only_fights() || pa.census.settlers(who) > 0;
            seats.retain(|s| can && g.entities.get(s.0).is_some_and(|e| g.enemies(player, e.owner)));
        }
        seats
    }

    /// Where an army goes that attacks `target`: to the door of a tower, or to the next house of a Dark Tribe, as near as
    /// the fire there lets it.
    pub(super) fn way_to(g: &Game, player: u8, target: Id) -> Option<Pos> {
        if g.dark_trains(target) { Self::falls_at(g, player, target).map(|to| Self::through_fire(g, player, to).0) } else { Self::door(g, target) }
    }

    /// In front of the house of a Dark Tribe that is to fall next.
    fn falls_at(g: &Game, player: u8, seat: Id) -> Option<Pos> {
        g.ai_before(g.ai_falls_next(player, seat))
    }

    /// How far an army gets on its way to `to` without being struck, and where its gardeners go on from there: both are
    /// `to` when nothing strikes it.
    fn through_fire(g: &Game, player: u8, to: Pos) -> (Pos, Pos) {
        let fires = g.dark_fires(player);
        let start = g.players.get(usize::from(player).wrapping_sub(1)).map(|p| p.start);
        let Some(start) = start.filter(|_| !fires.is_empty()) else { return (to, to) };
        let sector = g.tiling().sector(&g.world, to);
        let walks = |c: &Pos| g.world.inside(*c) && !g.world.blocked(*c) && g.tiling().sector(&g.world, *c) == sector;
        let struck = |c: &Pos| fires.iter().any(|f| f.0.dist(*c) <= f.1) && walks(c) && g.is_dark(*c);
        let (way, mut stands) = (to.dist(start).max(1), start);
        for k in (0..=way / ONWARD).rev().map(|n| n * ONWARD) {
            let at = Pos::new(to.x + (start.x - to.x) * k / way, to.y + (start.y - to.y) * k / way);
            let around = || Spiral::get().up_to(ROOM).iter().map(move |e| at.offset(e.dx.into(), e.dy.into()));
            if let Some(c) = around().find(struck) {
                return (stands, c);
            }
            // (water or a mountain may lie there)
            stands = around().find(walks).unwrap_or(stands);
        }
        (to, to)
    }

    /// How strong the temples and fortresses of `player`'s enemies within `r` of a place are by themselves, each of them with
    /// how far away it is.
    pub(super) fn fire(g: &Game, player: u8, at: Pos, r: i32) -> Vec<(u8, i64, i32)> {
        let near = g.dark_strongholds().into_iter().filter_map(|s| g.entities.get(s.0)).filter(|e| g.enemies(player, e.owner) && e.pos.dist(at) <= r);
        near.map(|e| (e.owner, SEAT + FIRE * g.dark_farms_near(e.owner, e.pos).min(MOST_FIRE) as i64, e.pos.dist(at))).collect()
    }

    /// Gardeners' agent: they go where the army holds a place, and clear the land beside its own towers meanwhile.
    pub(super) fn gardeners(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) -> (u32, u32) {
        let hostile = |q: u8| g.dark_full(q) && g.enemies(player, q) && !g.defeated(q);
        if !g.any_dark_full() || !(1..=g.players.len() as u8).any(hostile) {
            return (0, 0);
        }
        let dark = g.dark_full(player);
        let stype = if dark { DARK_GARDENER } else { GARDENER };
        let is_one = |e: &&Entity| e.alive && e.owner == player && matches!(&e.kind, Kind::Settler(s) if s.stype == stype && s.visible);
        let own: Vec<(Id, Pos, bool)> = g.entities.of(player).filter(is_one).map(|e| (e.id, e.pos, g.entities.settler(e.id).is_some_and(|s| s.is_idle()))).collect();
        let works_at = |id: Id| if dark { g.dark_circle(id).map(|c| c.0) } else { g.specialists.units.get(&id).map(|s| s.order) };
        let arrived = |id: Id| g.specialists.units.get(&id).is_some_and(|s| s.phase != Phase::GoOrder);
        let attacks = self.attack.state == 3 && g.dark_trains(self.attack.target);
        let house = if attacks { Self::falls_at(g, player, self.attack.target) } else { None };
        let aim = house.map(|to| (to, Self::through_fire(g, player, to)));
        let armies = self.squads.iter().filter(|s| s.kind == sk::ATTACK).filter_map(|s| Self::squad_center(g, s));
        let held = aim.filter(|(_, (stands, _))| armies.into_iter().any(|c| c.dist(*stands) <= NEAR));
        let mut orders = Vec::new();
        if let Some((house, (_, next))) = held {
            // (gardeners of a Dark Tribe make no land green)
            let to = if dark { house } else { next };
            // where they make a way nobody goes far from it, or it would never be whole; if it leads past the walls of a
            // house, that one falls first
            let way = to != house && g.dark_house_at(player, to).is_none();
            let far = if way { ROOM as i32 } else { NEAR };
            let strays = |id: Id, at: Pos| way && arrived(id) && at.dist(to) > far + ONWARD;
            let mut all: Vec<(i32, Id, bool)> = own.iter().map(|&(id, at, idle)| (at.dist(to), id, idle || strays(id, at))).collect();
            all.sort_unstable();
            // (half of its own stay with their work at home)
            all.truncate(if dark { all.len().div_ceil(2) } else { all.len() });
            let ids: Vec<Id> = all.iter().filter(|x| x.2 || works_at(x.1).is_none_or(|w| w.dist(to) > far)).map(|x| x.1).collect();
            if !ids.is_empty() {
                orders.push(if dark { Command::DarkWork { player, ids, at: to } } else { Command::MoveSpecialists { player, ids, to } });
            }
        } else if dark {
            // whoever was sent to an enemy comes back to his own land
            let abroad = |c: Pos| matches!(g.world.owner_at(c), o if o != 0 && g.enemies(player, o));
            let ids: Vec<Id> = own.iter().filter(|x| !attacks && works_at(x.0).is_some_and(abroad)).map(|x| x.0).collect();
            if !ids.is_empty() {
                orders.push(Command::DarkRoam { player, ids });
            }
        } else if own.iter().any(|x| x.2) {
            let places = Self::dark_beside_towers(g, player);
            for &(id, at, _) in own.iter().filter(|x| x.2) {
                let to = places.iter().copied().min_by_key(|c| (c.dist(at), c.y, c.x));
                // (nobody waits on foreign land for the next attack)
                let to = to.or_else(|| (!attacks && g.world.owner_at(at) != player && g.world.inside(pa.base)).then_some(pa.base));
                if let Some(to) = to {
                    orders.push(Command::MoveSpecialists { player, ids: vec![id], to });
                }
            }
        }
        // (whoever only fights is given them by those who see to the town)
        let called = !dark && pa.flags & 1 == 0 && !pa.only_fights() && self.fighters >= ARMY && g.peace_left() <= PREPARES;
        if called && own.len() < CALLED[usize::from(pa.level.clamp(1, 3)) - 1] {
            EcoAi::call(g, player, pa, GARDENER, good::SHOVEL, 1, &mut orders);
        }
        orders.into_iter().for_each(|o| g.ai_cmd(player, o));
        (0, 0)
    }

    /// Dark land of enemies beside its towers that nobody guards: for each tower the nearest.
    fn dark_beside_towers(g: &Game, player: u8) -> Vec<Pos> {
        if g.peace() {
            return Vec::new();
        }
        let seats: Vec<Pos> = g.dark_strongholds().iter().filter_map(|s| g.entities.get(s.0)).map(|e| e.pos).collect();
        let theirs = |c: Pos| {
            let w = &g.world;
            w.inside(c) && g.is_dark(c) && !w.blocked(c) && matches!(w.owner_at(c), o if g.dark_full(o) && g.enemies(player, o)) && seats.iter().all(|s| s.dist(c) > FIRE_REACH)
        };
        let beside = |tower: Id| {
            let flag = Self::ensign(g, tower)?;
            let sector = g.tiling().sector(&g.world, flag);
            let around = Spiral::get().up_to(AT_HOME).iter().step_by(2).map(|e| flag.offset(e.dx.into(), e.dy.into()));
            around.into_iter().find(|&c| theirs(c) && g.tiling().sector(&g.world, c) == sector)
        };
        g.ai_towers(player).iter().filter_map(|&t| beside(t)).filter(|&c| !g.enemy_fighter_within(c, player, SAFE)).collect()
    }
}
