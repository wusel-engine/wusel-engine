//! What a clever computer player does about its land besides putting towers at the border: it
//! tears down those that stand far inside by now, sends pioneers where nobody's land begins, and
//! makes carriers again of specialists who have nothing left to do.

use super::desk::Desk;
use super::eco::{EcoAi, b, sq_amount};
use super::needs::{COAL, GOLD, IRON, LITTLE, MOUNTAIN_STONES, ROCKS};
use super::{PlayerAi, SQ, sq_center, sq_of};
use crate::entity::{Entity, Id, Kind};
use crate::game::{Command, Game};
use crate::grid::{Pos, Spiral};
use crate::ids::{good, settler::CARRIER};
use crate::specialists::{GEOLOGIST, PIONEER, SABOTEUR, is_sign};

/// Every which cell around a tower is looked at.
const STEP: usize = 5;
/// The tower next to the first building of all stays.
const HOME: i32 = 16;
/// Nobody's fields a square has to have before pioneers go there.
const WORTH: i32 = 24;
/// Pioneers keep so many squares away from foreign land, and a group from the next one.
const APART: i32 = 2;
/// So many pioneers go to the same place together.
const GROUP: usize = 5;
/// One pioneer for so many carriers: whoever digs carries nothing.
const FOR_EACH: u32 = 6;
/// So many fields of the way are worth one of the land.
const WAY: i32 = 3;
/// A group that lacks somebody comes before a new aim.
const JOINS: i32 = 300;
/// A tool for a specialist is only made with more iron than this.
const SPARE_IRON: u32 = 8;
/// Geologists are out for a while and at home three times as long.
const OUT: u32 = 3 * 840;

impl EcoAi {
    /// One small tower at a time that holds nothing anybody could take: what lies around it is held
    /// by other manned ones as well, or so far inside that no tower beyond the border reaches it.
    /// The soldier, the ground and half of the stones and boards are of more use elsewhere, and the
    /// land stays.
    pub(super) fn tear_down(&self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        let reach = g.numbers().territory_reach(b::SMALLTOWER);
        let manned = g.mil.towers.iter().filter(|(_, t)| t.occupied);
        // (a claim is round, not six-sided: so far it goes in every direction)
        let holds = |(&id, t): (&Id, &crate::military::Tower)| {
            let e = g.entities.get(id).filter(|e| e.alive && e.uid == t.uid && e.owner == player)?;
            Some((id, e.pos, g.numbers().territory_reach(g.entities.building(id)?.btype) * 8 / 10))
        };
        let towers: Vec<(Id, Pos, i32)> = manned.filter_map(holds).collect();
        let around = |at: Pos, r: i32| {
            let cells = Spiral::get().up_to(r as usize).iter().step_by(STEP).map(move |e| at.offset(e.dx.into(), e.dy.into()));
            cells.filter(|c| g.world.inside(*c))
        };
        // (somebody could stand there and build)
        let beyond = |c: Pos| g.world.owner_at(c) != player && !g.world.blocked(c);
        let spare = |id: Id, at: Pos| {
            let near: Vec<_> = towers.iter().filter(|t| t.0 != id && t.1.dist(at) <= 2 * reach).collect();
            let alone = |c: Pos| g.world.owner_at(c) == player && !near.iter().any(|t| t.1.dist(c) <= t.2);
            around(at, reach).filter(|c| alone(*c)).all(|c| !around(c, reach).any(beyond))
        };
        let quiet = |at: Pos| super::mil::MilAi::influence(&super::mil::MilAi::units(g), at, 2 * reach, |o| g.enemies(player, o)) == 0;
        let small = |id: Id| g.entities.building(id).is_some_and(|x| x.btype == b::SMALLTOWER);
        let old = towers.iter().filter(|t| small(t.0) && t.1.dist(pa.base) > HOME);
        let Some(id) = old.filter(|t| spare(t.0, t.1)).find(|t| quiet(t.1)).map(|t| t.0) else { return };
        g.ai_cmd(player, Command::Demolish { id });
    }

    /// Those specialists of a type who have nothing to do.
    fn idle_specialists(g: &Game, player: u8, stype: u16) -> Vec<(Id, Pos)> {
        let idle = |e: &&Entity| e.alive && e.owner == player && matches!(&e.kind, Kind::Settler(s) if s.stype == stype && s.is_idle());
        g.entities.of(player).filter(idle).map(|e| (e.id, e.pos)).collect()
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
    /// such land they carry things.
    pub(super) fn pioneers(&self, g: &mut Desk, player: u8, pa: &PlayerAi, most: u32) {
        let idle = Self::idle_specialists(g, player, PIONEER);
        let there = pa.census.settlers(PIONEER);
        let most = most.min((pa.census.settlers(CARRIER) + there) / FOR_EACH);
        if idle.is_empty() && there >= most {
            return;
        }
        let digs = |id: Id| g.entities.get(id).is_some_and(|e| e.owner == player) && g.entities.settler(id).is_some_and(|s| s.stype == PIONEER);
        let mut taken: Vec<(i32, i32)> = g.specialists.units.iter().filter(|(id, _)| digs(**id)).map(|(_, s)| sq_of(s.order)).collect();
        let apart = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs().max((a.1 - b.1).abs());
        let places = self.free_land(g, player);
        let mut orders = Vec::new();
        for (id, at) in idle {
            let sector = g.tiling().sector(&g.world, at);
            // (not all of them on the same field)
            let cell = |q: (i32, i32), n: usize| {
                let cells = (0..SQ * SQ).map(|k| Pos::new(q.0 * SQ + k % SQ, q.1 * SQ + k / SQ)).filter(|&c| g.world.inside(c));
                let free = |c: &Pos| g.world.owner_at(*c) == 0 && !g.world.blocked(*c) && g.tiling().sector(&g.world, *c) == sector;
                let mut free: Vec<Pos> = cells.filter(free).collect();
                free.sort_unstable_by_key(|c| (c.dist(at), c.y, c.x));
                free.get(3 * n).or(free.first()).copied()
            };
            let mates = |q: (i32, i32)| taken.iter().filter(|t| apart(**t, q) <= 1).count();
            let near = |q: (i32, i32)| taken.iter().any(|t| apart(*t, q) <= APART);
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
            match best.iter().take(4).find_map(|p| cell(p.1, p.2).map(|c| (p.1, c))) {
                Some((q, to)) => {
                    taken.push(q);
                    orders.push(Command::MoveSpecialists { player, ids: vec![id], to });
                }
                None => orders.push(Command::DismissSpecialists { player, ids: vec![id] }),
            }
        }
        if there < most && !places.is_empty() {
            Self::call(g, player, pa, PIONEER, good::SHOVEL, 1, &mut orders);
        }
        orders.into_iter().for_each(|o| g.ai_cmd(player, o));
    }

    /// One more specialist, if more than `keeps` of his tools are there; else one of them is made.
    fn call(g: &Game, player: u8, pa: &PlayerAi, stype: u16, tool: u8, keeps: u32, orders: &mut Vec<Command>) {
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

    /// Geologists look at the mountains in its land now and then, up to `most` of them; those who
    /// have done so carry things again.
    pub(super) fn geologists(&self, g: &mut Desk, player: u8, pa: &PlayerAi, most: u32) {
        let out = (g.tick / OUT) % 4 == 1;
        let w = &g.world;
        let mountain = |c: Pos| w.inside(c) && w.ground[w.idx(c)] >> 4 == 2;
        let signed = |c: Pos| Spiral::get().up_to(4).iter().map(|e| c.offset(e.dx.into(), e.dy.into())).any(|n| w.inside(n) && is_sign(w.deco[w.idx(n)]));
        let known = |c: Pos| mountain(c) && !w.blocked(c) && w.owner_at(c) == player && !signed(c);
        let squares = || self.own_squares(g, player).into_iter().map(|q| sq_center(q.0, q.1)).filter(|c| known(*c));
        let mut orders = Vec::new();
        let mut taken: Vec<Pos> = Vec::new();
        for (id, at) in Self::idle_specialists(g, player, GEOLOGIST) {
            let sector = g.tiling().sector(w, at);
            let fits = |c: &Pos| g.tiling().sector(w, *c) == sector && taken.iter().all(|t| t.dist(*c) > SQ);
            let to = if out { squares().filter(fits).min_by_key(|c| (c.dist(at), c.y, c.x)) } else { None };
            orders.push(match to {
                Some(to) => {
                    taken.push(to);
                    Command::MoveSpecialists { player, ids: vec![id], to }
                }
                None => Command::DismissSpecialists { player, ids: vec![id] },
            });
        }
        let there = pa.census.settlers(GEOLOGIST);
        // (not before there is a smith: the first hammers are his and the builders')
        if out && there < most && pa.census.built(b::TOOLSMITH) > 0 && orders.is_empty() && squares().nth(there as usize).is_some() {
            Self::call(g, player, pa, GEOLOGIST, good::HAMMER, 1, &mut orders);
        }
        orders.into_iter().for_each(|o| g.ai_cmd(player, o));
    }
}
