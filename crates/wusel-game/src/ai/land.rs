//! What a clever computer player does about its land besides putting towers at the border: it
//! tears down those that stand far inside by now, sends pioneers where nobody's land begins, and
//! makes carriers again of specialists who have nothing left to do.

use super::desk::Desk;
use super::eco::{EcoAi, b};
use super::{PlayerAi, SQ, sq_center, sq_of};
use crate::entity::{Entity, Id, Kind};
use crate::game::{Command, Game};
use crate::grid::{Pos, Spiral};
use crate::specialists::{GEOLOGIST, PIONEER};
use crate::world::ground;

/// A tower stands inside if everything so far beyond its own claim is ours, too.
const BEYOND: i32 = 12;
/// Every which cell around a tower is looked at.
const STEP: usize = 5;
/// The tower next to the first building of all stays.
const HOME: i32 = 16;
/// Nobody's fields a square has to have before a pioneer goes there.
const WORTH: i32 = 24;
/// Pioneers keep so many squares away from foreign land, and from each other.
const APART: i32 = 2;

impl EcoAi {
    /// One tower at a time whose land others hold now: the soldier and half of the stones and
    /// boards are of more use elsewhere. (The land stays.) Where somebody could come from the sea
    /// it is kept.
    pub(super) fn tear_down(&self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        let reach = g.numbers().territory_reach(b::SMALLTOWER) + BEYOND;
        let inside = |at: Pos| {
            let cells = Spiral::get().up_to(reach as usize).iter().step_by(STEP).map(|e| at.offset(e.dx.into(), e.dy.into()));
            cells.filter(|c| g.world.inside(*c)).all(|c| {
                let i = g.world.idx(c);
                let sea = ground::is_water(g.world.ground[i]) && g.world.ground[i] >> 4 == 0;
                !sea && (g.world.owner[i] == player || g.world.blocked(c))
            })
        };
        let towers = || pa.census.buildings.iter().filter(|x| x.btype == b::SMALLTOWER && x.built);
        let old = towers().filter(|x| pa.census.occupied.contains(&(x.id, x.uid)) && x.pos.dist(pa.base) > HOME);
        let quiet = |at: Pos| super::mil::MilAi::influence(&super::mil::MilAi::units(g), at, 2 * reach, |o| g.enemies(player, o)) == 0;
        let Some(id) = old.filter(|x| g.entities.building(x.id).is_some()).find(|x| inside(x.pos) && quiet(x.pos)).map(|x| x.id) else { return };
        g.ai_cmd(player, Command::Demolish { id });
    }

    /// Those specialists of a type who have nothing to do.
    fn idle_specialists(g: &Game, player: u8, stype: u16) -> Vec<(Id, Pos)> {
        let idle = |e: &&Entity| e.alive && e.owner == player && matches!(&e.kind, Kind::Settler(s) if s.stype == stype && s.is_idle());
        g.entities.of(player).filter(idle).map(|e| (e.id, e.pos)).collect()
    }

    /// Sends its pioneers to nobody's land along the border, first to where there is something in
    /// the ground, and calls for more of them up to `most`; without such land they carry things.
    pub(super) fn pioneers(&self, g: &mut Desk, player: u8, pa: &PlayerAi, most: u32) {
        let mut taken: Vec<(i32, i32)> = g.specialists.units.iter().filter(|(id, _)| g.entities.get(**id).is_some_and(|e| e.owner == player)).map(|(_, s)| sq_of(s.order)).collect();
        let apart = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs().max((a.1 - b.1).abs());
        let res = &g.ai.res;
        let places: Vec<(i32, (i32, i32))> = self
            .border
            .iter()
            .flat_map(|&(x, y)| [(x, y), (x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)])
            .filter_map(|q| {
                let s = res.get(q.0, q.1)?;
                let foreign = (-APART..=APART).flat_map(|dx| (-APART..=APART).map(move |dy| (q.0 + dx, q.1 + dy))).filter_map(|n| res.get(n.0, n.1)).any(|s| s.owners().any(|o| o != player));
                let water = i32::from(s.ground[0]) + i32::from(s.ground[6]);
                let free = i32::from(s.owned_by(0u8)) - water;
                // coal, iron, gold and stones
                let ore: i32 = [1, 2, 3, 5, 6].iter().map(|&k| i32::from(s.res[k])).sum();
                (!foreign && free >= WORTH).then_some((free + ore.min(400), q))
            })
            .collect();
        let mut orders = Vec::new();
        for (id, at) in Self::idle_specialists(g, player, PIONEER) {
            let sector = g.tiling().sector(&g.world, at);
            let cell = |q: (i32, i32)| {
                let cells = (0..SQ * SQ).map(|k| Pos::new(q.0 * SQ + k % SQ, q.1 * SQ + k / SQ)).filter(|&c| g.world.inside(c));
                let ours = |c: &Pos| g.world.owner_at(*c) == 0 && !g.world.blocked(*c) && g.tiling().sector(&g.world, *c) == sector;
                cells.filter(ours).min_by_key(|c| (c.dist(at), c.y, c.x))
            };
            let mut best: Vec<_> = places.iter().filter(|p| taken.iter().all(|t| apart(*t, p.1) > APART)).map(|p| (p.0 - 3 * sq_center(p.1.0, p.1.1).dist(at), p.1)).collect();
            best.sort_unstable_by(|a, b| b.cmp(a));
            match best.iter().take(4).find_map(|p| cell(p.1).map(|c| (p.1, c))) {
                Some((q, to)) => {
                    taken.push(q);
                    orders.push(Command::MoveSpecialists { player, ids: vec![id], to });
                }
                None => orders.push(Command::DismissSpecialists { player, ids: vec![id] }),
            }
        }
        let there = pa.census.settlers(PIONEER);
        let called = g.players[usize::from(player) - 1].want_special[usize::from(PIONEER - crate::specialists::SABOTEUR)];
        if there < most && called <= 0 && places.len() > there as usize && pa.census.stock(crate::ids::good::SHOVEL) > 0 {
            orders.push(Command::WantSpecialists { player, stype: PIONEER, delta: 1 });
        }
        orders.into_iter().for_each(|o| g.ai_cmd(player, o));
    }

    /// Geologists look at a mountain nearby; those who have done so carry things again.
    pub(super) fn geologists(&self, g: &mut Desk, player: u8) {
        let mountain = |c: Pos| g.world.inside(c) && g.world.ground[g.world.idx(c)] >> 4 == 2;
        let around = |at: Pos, r: usize| Spiral::get().up_to(r).iter().map(move |e| at.offset(e.dx.into(), e.dy.into()));
        let mut orders = Vec::new();
        for (id, at) in Self::idle_specialists(g, player, GEOLOGIST) {
            let sector = g.tiling().sector(&g.world, at);
            let unknown = |c: &Pos| mountain(*c) && !g.world.blocked(*c) && g.world.owner_at(*c) == player && g.tiling().sector(&g.world, *c) == sector;
            orders.push(match around(at, 40).find(unknown).filter(|_| !mountain(at)) {
                Some(to) => Command::MoveSpecialists { player, ids: vec![id], to },
                None => Command::DismissSpecialists { player, ids: vec![id] },
            });
        }
        orders.into_iter().for_each(|o| g.ai_cmd(player, o));
    }
}
