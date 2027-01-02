//! What a clever computer player does about its land besides putting towers at the border: it
//! tears down those that stand far inside by now, sends pioneers where nobody's land begins, and
//! makes carriers again of specialists who have nothing left to do.

use super::desk::Desk;
use super::eco::{EcoAi, b, sq_amount};
use super::hands::FEW_HANDS;
use super::needs::{COAL, GOLD, IRON, LITTLE, MOUNTAIN_STONES, ROCKS};
use super::{PlayerAi, SQ, sq_center, sq_of};
use crate::entity::{Activity, Entity, Id, Kind};
use crate::game::{Command, Game};
use crate::grid::{DIRS, Pos, SPIRAL_MAX_RING, Spiral};
use crate::ids::{good, settler::{CARRIER, DIGGER}};
use crate::specialists::{GEOLOGIST, PIONEER, SABOTEUR, is_sign};

/// Every which cell around a tower is looked at.
const STEP: usize = 5;
/// A small tower next to the first building of all stays.
const HOME: i32 = 16;
/// Nobody's fields a square has to have before pioneers go there.
const WORTH: i32 = 24;
/// Pioneers keep so many squares away from foreign land, and a group from the next one.
const APART: i32 = 2;
/// So many pioneers go to the same place together.
const GROUP: usize = 5;
/// One pioneer for so many carriers: whoever digs carries nothing.
const FOR_EACH: u32 = 6;
/// They begin so far from each other.
const BESIDE: i32 = 3;
/// So many of the best places are tried: a mountain or water may be between.
const TRIES: usize = 12;
/// So many fields of the way are worth one of the land.
const WAY: i32 = 3;
/// A group that lacks somebody comes before a new aim.
const JOINS: i32 = 300;
/// A tool for a specialist is only made with more iron than this.
const SPARE_IRON: u32 = 8;
/// So many geologists it calls for if it has none.
const CALLED: u32 = 2;
/// Geologists are out for a while and at home three times as long.
const OUT: u32 = 3 * 840;
/// Pioneers of an easy or a normal one that is stuck, and how long nobody of it looks for land at the beginning.
const IN_NEED: u32 = 5;
const NOT_YET: u32 = 5 * 840;

/// So large may a gap be that a clever computer player's pioneers close by the way.
const GAP: usize = 12;

impl Game {
    /// The pioneers of this player keep their land in one piece: those of a clever computer player.
    /// (People send theirs where they like, and the original's computer players know no better.)
    pub(crate) fn neat_pioneers(&self, player: u8) -> bool {
        let ai = self.ai.players.get(usize::from(player).wrapping_sub(1));
        ai.is_some_and(|a| a.level > 0 && a.sturdy(self))
    }

    /// A computer player of the rules sends this player's pioneers where it likes, as soon as they have nothing to do.
    pub fn leads_pioneers(&self, player: u8) -> bool {
        let ai = self.ai.players.get(usize::from(player).wrapping_sub(1));
        ai.is_some_and(|a| a.level > 0 && a.flags & 1 == 0 && !a.only_fights() && a.sturdy(self) && a.skill().pioneers > 0)
    }

    /// A field that lies along the player's land, not only at a corner of it.
    pub(crate) fn joins_land(&self, player: u8, c: Pos) -> bool {
        DIRS.iter().filter(|d| self.world.owner_at(c.offset(d.0, d.1)) == player).count() >= 2
    }

    /// Nobody's fields beside this one that the player's land has closed in, such as those below
    /// trees and stones, which nobody can work on.
    pub(crate) fn gaps_beside(&self, player: u8, c: Pos) -> Vec<Pos> {
        let w = &self.world;
        let mut all: Vec<Pos> = Vec::new();
        let around = |c: Pos| DIRS.iter().map(move |d| c.offset(d.0, d.1)).filter(|n| w.inside(*n) && !crate::world::ground::is_water(w.ground[w.idx(*n)]));
        for first in around(c).filter(|n| w.owner_at(*n) == 0) {
            if all.contains(&first) {
                continue;
            }
            let (mut gap, mut k, mut closed) = (vec![first], 0, true);
            while closed && k < gap.len() {
                for n in around(gap[k]) {
                    match w.owner_at(n) {
                        0 if gap.contains(&n) => {}
                        0 => gap.push(n),
                        o => closed &= o == player,
                    }
                }
                k += 1;
                closed &= gap.len() <= GAP;
            }
            if closed {
                all.append(&mut gap);
            }
        }
        all
    }
}

/// So many small towers stay in any case, and with an enemy's tower nearer than so many times what
/// one of them reaches all that hold land.
const FEW_TOWERS: usize = 1;
const FAR: i32 = 3;

impl EcoAi {
    /// Small towers that hold nothing anybody could take, one at a time or all at once: what lies around it is held
    /// by other manned ones as well, or so far inside that no tower beyond the border reaches it.
    /// The soldiers, the ground and half of the stones and boards are of more use elsewhere, and the
    /// land stays: so whoever knows that keeps only one. Where an enemy has land, towers or soldiers near
    /// by every one stays.
    pub(super) fn tear_down(&self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        let reach = g.numbers().territory_reach(b::SMALLTOWER);
        // (a claim is round, not six-sided: so far it goes in every direction)
        let holds = |&id: &Id| {
            let t = g.mil.towers.get(&id).filter(|t| t.occupied)?;
            let e = g.entities.get(id).filter(|e| e.uid == t.uid)?;
            Some((id, e.pos, g.numbers().territory_reach(g.entities.building(id)?.btype) * 8 / 10))
        };
        let mut towers: Vec<(Id, Pos, i32)> = g.ai_towers(player).iter().filter_map(holds).collect();
        let around = |at: Pos, r: i32| {
            let cells = Spiral::get().up_to(r as usize).iter().step_by(STEP).map(move |e| at.offset(e.dx.into(), e.dy.into()));
            cells.filter(|c| g.world.inside(*c))
        };
        // (somebody could stand there and build)
        let beyond = |c: Pos| g.world.owner_at(c) != player && !g.world.blocked(c);
        let spare = |towers: &[(Id, Pos, i32)], id: Id, at: Pos| {
            let near: Vec<_> = towers.iter().filter(|t| t.0 != id && t.1.dist(at) <= 2 * reach).collect();
            let alone = |c: Pos| g.world.owner_at(c) == player && !near.iter().any(|t| t.1.dist(c) <= t.2);
            around(at, reach).filter(|c| alone(*c)).all(|c| !around(c, reach).any(beyond))
        };
        let foreign = |c: Pos| g.enemies(player, g.world.owner_at(c));
        let quiet = |at: Pos| !around(at, (reach * 3 / 2).min(SPIRAL_MAX_RING)).any(foreign) && super::mil::MilAi::influence(&super::mil::MilAi::units(g), at, 2 * reach, |o| g.enemies(player, o)) == 0;
        let small = |id: Id| g.entities.building(id).is_some_and(|x| x.btype == b::SMALLTOWER);
        // (2: also those that hold land, which stays, down to one, as long as no enemy has a tower far around)
        let many = |towers: &[(Id, Pos, i32)]| pa.skill().tears_down > 1 && towers.iter().filter(|t| small(t.0)).count() > FEW_TOWERS;
        let hostile = |e: &Entity| g.enemies(player, e.owner);
        let far = |at: Pos| g.mil.towers.keys().filter_map(|&id| g.entities.get(id)).filter(|e| e.alive && hostile(e)).all(|e| e.pos.dist(at) > FAR * reach);
        // (the large tower it begins with as well, which stands in the middle of the town: once there is a
        // barracks, and only if another tower as strong holds the land. Never a castle: that holds far more)
        let large = |id: Id| g.entities.building(id).is_some_and(|x| x.btype == b::BIGTOWER);
        let next = |towers: &[(Id, Pos, i32)]| {
            let strong = towers.iter().filter(|t| !small(t.0)).count();
            let begun_with = |t: &(Id, Pos, i32)| large(t.0) && t.1.dist(pa.base) <= HOME && strong > 1 && pa.census.built(b::BARRACKS) > 0;
            let old = towers.iter().filter(|t| small(t.0) && t.1.dist(pa.base) > HOME || begun_with(t));
            let many = many(towers);
            old.filter(|t| spare(towers, t.0, t.1) || many && far(t.1)).find(|t| quiet(t.1)).map(|t| t.0)
        };
        let most = if pa.skill().tears_down > 2 { towers.len() } else { 1 };
        let mut gone = Vec::new();
        while gone.len() < most
            && let Some(id) = next(&towers)
        {
            towers.retain(|t| t.0 != id);
            gone.push(id);
        }
        for id in gone {
            g.ai_cmd(player, Command::Demolish { id });
        }
    }

    /// Those specialists of a type who have nothing to do.
    fn idle_specialists(g: &Game, player: u8, stype: u16) -> Vec<(Id, Pos)> {
        let idle = |e: &&Entity| e.alive && e.owner == player && matches!(&e.kind, Kind::Settler(s) if s.stype == stype && s.is_idle());
        g.entities.of(player).filter(idle).map(|e| (e.id, e.pos)).collect()
    }

    /// How many of these specialists it has. With an easy or a normal one those count, too, who are still on the way to their tool: that
    /// takes longer than until its next turn, and it would call somebody else for the same place again and again. (The hard one does so,
    /// and its strength has been measured with it.)
    fn there_or_soon(g: &Game, player: u8, pa: &PlayerAi, stype: u16) -> u32 {
        if !pa.is_original() {
            return pa.census.settlers(stype);
        }
        let soon = |a: &Activity| matches!(a, Activity::Convert { profession, .. } if *profession == stype);
        let is = |e: &&Entity| e.alive && e.owner == player && matches!(&e.kind, Kind::Settler(s) if s.stype == stype || soon(&s.activity));
        g.entities.of(player).filter(is).count() as u32
    }

    /// Of what lies in the ground this counts so much: most of all the stones if it has few of
    /// them, then coal, iron and gold that it lacks.
    fn lacks_in_ground(&self, g: &Game, player: u8) -> [(i32, i32); 5] {
        let codes = [(MOUNTAIN_STONES, 6), (ROCKS, 6), (COAL, 4), (IRON, 4), (GOLD, 4)];
        let there = codes.map(|c| self.in_ground(g, player, c.0));
        let stones = there[0] + there[1] >= 2 * LITTLE;
        std::array::from_fn(|k| {
            let (code, weight) = codes[k];
            let enough = if k < 2 { stones } else { there[k] >= LITTLE };
            (code, if enough { 1 } else { weight })
        })
    }

    /// Where pioneers could go: squares along the border with nobody's fields, and what the land
    /// there and behind it is worth.
    fn free_land(&self, g: &Game, player: u8) -> Vec<(i32, (i32, i32))> {
        let res = &g.ai.res;
        let weights = self.lacks_in_ground(g, player);
        let around = |q: (i32, i32), r: i32| (-r..=r).flat_map(move |dx| (-r..=r).map(move |dy| (dx, dy))).map(move |(dx, dy)| ((q.0 + dx, q.1 + dy), dx.abs().max(dy.abs())));
        let ore = |q: (i32, i32)| -> i32 { weights.iter().map(|w| w.1 * sq_amount(g, q.0, q.1, w.0) as i32).sum() };
        let mut squares: Vec<(i32, i32)> = self.border.iter().flat_map(|&(x, y)| [(x, y), (x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]).collect();
        squares.sort_unstable();
        squares.dedup();
        let worth = |q: (i32, i32)| {
            let s = res.get(q.0, q.1)?;
            let foreign = around(q, APART).filter_map(|(n, _)| res.get(n.0, n.1)).any(|s| s.owners().any(|o| o != player));
            let water = i32::from(s.ground[0]) + i32::from(s.ground[6]);
            let free = i32::from(s.owned_by(0u8)) - water;
            // (what lies behind it counts, too: they work their way there)
            let ahead = |(n, far): ((i32, i32), i32)| res.get(n.0, n.1).filter(|s| s.owned_by(0u8) > 0).map_or(0, |_| ore(n) / (1 + far));
            (!foreign && free >= WORTH).then(|| (free + around(q, APART).map(ahead).sum::<i32>().min(1000), q))
        };
        squares.into_iter().filter_map(worth).collect()
    }

    /// Sends its pioneers to nobody's land along the border, in groups, first to where there is
    /// something in the ground that it lacks, and calls for more of them up to `most`; without
    /// such land they carry things. They begin at the border, side by side, so that the new land is
    /// one with the old: on mountains, too, no single fields.
    pub(super) fn pioneers(&self, g: &mut Desk, player: u8, pa: &PlayerAi, most: u32) {
        let idle = Self::idle_specialists(g, player, PIONEER);
        let there = pa.census.settlers(PIONEER);
        let most = most.min((pa.census.settlers(CARRIER) + there) / FOR_EACH);
        let there = Self::there_or_soon(g, player, pa, PIONEER);
        if idle.is_empty() && there >= most {
            return;
        }
        let digs = |id: Id| g.entities.get(id).is_some_and(|e| e.owner == player) && g.entities.settler(id).is_some_and(|s| s.stype == PIONEER);
        let mut taken: Vec<Pos> = g.specialists.units.iter().filter(|(id, _)| digs(**id)).map(|(_, s)| s.order).collect();
        let apart = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs().max((a.1 - b.1).abs());
        let places = if g.tweaks.no_pioneers { Vec::new() } else { self.free_land(g, player) };
        // where one who stands at `at` goes, beside those who are out already
        let place_for = |at: Pos, taken: &[Pos]| {
            let sector = g.tiling().sector(&g.world, at);
            let mates = |q: (i32, i32)| taken.iter().filter(|t| apart(sq_of(**t), q) <= 1).count();
            let near = |q: (i32, i32)| taken.iter().any(|t| apart(sq_of(*t), q) <= APART);
            // a free field at the border in the square, or else beside it: next to the others of the
            // group, but not on theirs
            let own = |c: Pos| g.joins_land(player, c);
            let free = |c: &Pos| g.world.inside(*c) && g.world.owner_at(*c) == 0 && !g.world.blocked(*c) && own(*c) && g.tiling().sector(&g.world, *c) == sector;
            let cell = |q: (i32, i32)| {
                let first = taken.iter().find(|t| apart(sq_of(**t), q) <= 1).copied();
                let room = |c: &Pos| taken.iter().all(|t| t.dist(*c) >= BESIDE);
                let nearest = |from: i32, wide: i32, to: Pos| {
                    let cells = (0..wide * wide).map(|k| Pos::new(q.0 * SQ + from + k % wide, q.1 * SQ + from + k / wide));
                    cells.filter(free).filter(room).min_by_key(|c| (c.dist(to), c.y, c.x))
                };
                nearest(0, SQ, first.unwrap_or(at)).or_else(|| nearest(-SQ, 3 * SQ, first.unwrap_or(sq_center(q.0, q.1))))
            };
            let mut best: Vec<(i32, (i32, i32), usize)> = places
                .iter()
                .filter_map(|&(worth, q)| {
                    let n = mates(q);
                    let way = WAY * sq_center(q.0, q.1).dist(at);
                    let goes = if n > 0 { n < GROUP } else { !near(q) };
                    goes.then_some((worth - way + if n > 0 { JOINS } else { 0 }, q, n))
                })
                .collect();
            best.sort_unstable_by(|a, b| b.cmp(a));
            best.iter().take(TRIES).find_map(|p| cell(p.1))
        };
        let mut orders = Vec::new();
        for (id, at) in idle {
            match place_for(at, &taken) {
                Some(to) => {
                    taken.push(to);
                    orders.push(Command::MoveSpecialists { player, ids: vec![id], to });
                }
                None => orders.push(Command::DismissSpecialists { player, ids: vec![id] }),
            }
        }
        if there < most && !places.is_empty() {
            let mut calls = Vec::new();
            Self::call(g, player, pa, PIONEER, good::SHOVEL, 1, &mut calls);
            // (an easy or a normal one looks first whether he could go anywhere. If all that is left lies across the water or
            // between rocks he would carry things again at once, and the next one would be called, for ever)
            if !pa.is_original() || !calls.is_empty() && place_for(pa.base, &taken).is_some() {
                orders.append(&mut calls);
            }
        }
        orders.into_iter().for_each(|o| g.ai_cmd(player, o));
    }

    /// The most pioneers it wants now. The first shovels are the diggers'; whoever plays as the original's has few of them, and more
    /// when it is stuck: nothing is being built, or something it wants finds no place on its land.
    pub(super) fn pioneers_wanted(&self, g: &Game, pa: &PlayerAi) -> u32 {
        let skill = pa.skill();
        let diggers = pa.census.settlers(DIGGER) as i32;
        if !pa.is_original() {
            return if diggers >= 2 * FEW_HANDS.min(skill.diggers) - 2 { skill.pioneers as u32 } else { 0 };
        }
        let stuck = pa.census.buildings.iter().all(|b| b.built) || !self.no_place.is_empty();
        match g.tick > NOT_YET {
            true if stuck => IN_NEED.max(skill.pioneers as u32),
            true if diggers >= FEW_HANDS => skill.pioneers as u32,
            _ => 0,
        }
    }

    /// One more specialist, if more than `keeps` of his tools are there; else one of them is made.
    pub(super) fn call(g: &Game, player: u8, pa: &PlayerAi, stype: u16, tool: u8, keeps: u32, orders: &mut Vec<Command>) {
        let p = &g.players[usize::from(player) - 1];
        let called = p.want_special[usize::from(stype - SABOTEUR)];
        if called > 0 {
            return;
        }
        if pa.census.stock(tool) > keeps {
            orders.push(Command::WantSpecialists { player, stype, delta: 1 });
        } else if pa.census.built(b::TOOLSMITH) > 0 && [tool, good::PICKAXE].iter().all(|t| p.tool_orders[usize::from(*t)] == 0) && pa.census.stock(good::IRONBAR) > SPARE_IRON {
            orders.push(Command::SetToolOrder { player, good: tool, count: 1 });
        }
    }

    /// Geologists look at every mountain in its land, as people's do: those it begins with, and otherwise up to
    /// `most` of them now and then. They stay geologists as long as there is a mountain to look at.
    pub(super) fn geologists(&self, g: &mut Desk, player: u8, pa: &PlayerAi, most: u32) {
        let out = (g.tick / OUT) % 4 == 1;
        let w = &g.world;
        let mountain = |c: Pos| w.inside(c) && w.ground[w.idx(c)] >> 4 == 2;
        let signed = |c: Pos| Spiral::get().up_to(4).iter().map(|e| c.offset(e.dx.into(), e.dy.into())).any(|n| w.inside(n) && is_sign(w.deco[w.idx(n)]));
        let known = |c: Pos| mountain(c) && !w.blocked(c) && w.owner_at(c) == player && !signed(c);
        // (the middle of a square, and those of its quarters: a mountain may only touch it)
        let points = |q: (i32, i32)| [(0, 0), (-4, -4), (4, -4), (-4, 4), (4, 4)].map(|d| sq_center(q.0, q.1).offset(d.0, d.1));
        let squares = || self.own_squares(g, player).iter().filter_map(|&q| points(q).into_iter().find(|c| known(*c)));
        let mut orders = Vec::new();
        let mut taken: Vec<Pos> = Vec::new();
        let there = Self::there_or_soon(g, player, pa, GEOLOGIST);
        // (without a mountain to look at an easy or a normal one lets go only those it has too many of, the hard one all of them)
        let mut too_many = if pa.is_original() { there.saturating_sub(most) } else if there > most { u32::MAX } else { 0 };
        for (id, at) in Self::idle_specialists(g, player, GEOLOGIST) {
            let sector = g.tiling().sector(w, at);
            let fits = |c: &Pos| g.tiling().sector(w, *c) == sector && taken.iter().all(|t| t.dist(*c) > SQ);
            // (whoever has seen all of them waits for new land)
            match squares().filter(fits).min_by_key(|c| (c.dist(at), c.y, c.x)) {
                Some(to) => {
                    taken.push(to);
                    orders.push(Command::MoveSpecialists { player, ids: vec![id], to });
                }
                None if too_many > 0 => {
                    too_many -= 1;
                    orders.push(Command::DismissSpecialists { player, ids: vec![id] });
                }
                None => {}
            }
        }
        // (not before there is a smith: the first hammers are his and the builders')
        if out && there < most.min(CALLED) && pa.census.built(b::TOOLSMITH) > 0 && orders.is_empty() && squares().nth(there as usize).is_some() {
            Self::call(g, player, pa, GEOLOGIST, good::HAMMER, 1, &mut orders);
        }
        orders.into_iter().for_each(|o| g.ai_cmd(player, o));
    }
}
