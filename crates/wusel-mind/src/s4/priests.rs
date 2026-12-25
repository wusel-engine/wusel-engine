// SPDX-License-Identifier: GPL-3.0-or-later

//! What priests do between the fights: the spells that bring goods. The computer player of the
//! rules casts only those for a fight, so some mana is kept for the next one.
//!
//! Every spell is worth something at some place at this moment, and the one that brings most for
//! its mana is cast, if that is enough. Each costs more than the time before, so they take turns.

use super::{Body, scale};
use wusel_game::ai::PlayerAi;
use wusel_game::crops::{STAGE_RIPE, is_crop};
use wusel_game::entity::{Building, Id, Kind, PileRole};
use wusel_game::folk::{self, Effect};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::{building as b, good};
use wusel_game::magic::spell;
use wusel_game::military::DARK_TRIBE;
use wusel_game::world::flag;

/// Seconds between two of these spells.
const PAUSE: u32 = 12;
/// What a unit of mana has to bring at least, in tenths of a board.
const LEAST: i64 = 12;
/// Kinds of resources in the land.
const FISH: u8 = 0;
const SURFACE_STONE: u8 = 6;
const FOOD: [u8; 3] = [good::FISH, good::MEAT, good::BREAD];

/// What a good is worth, in tenths of a board: more if there is hardly any, less if there is
/// plenty.
fn worth(own: &PlayerAi, good: u8) -> i64 {
    let usual = match good {
        good::LOG | good::FISH | good::MEAT | good::BREAD => 8,
        good::SULFUR => 5,
        good::IRONBAR => 35,
        good::GOLDBAR => 45,
        _ => 10,
    };
    match own.census.stock(good) {
        ..8 => usual * 2,
        8..40 => usual,
        _ => usual / 2,
    }
}

/// So many of a good must be left when a spell turns them into something else.
fn spare(good: u8) -> i64 {
    match good {
        good::BOARD | good::STONE => 25,
        good::FISH => 15,
        _ => 6,
    }
}

/// The best of some places.
fn best(places: impl Iterator<Item = Pos>, value: impl Fn(Pos) -> i64) -> Option<(i64, Pos)> {
    places.map(|p| (value(p), p)).max_by_key(|&(v, p)| (v, p.y, p.x)).filter(|x| x.0 > 0)
}

/// Amount of a resource around a place.
fn lies(g: &Game, at: Pos, radius: i32, kind: u8) -> i64 {
    let near = Spiral::get().up_to(radius as usize).iter().map(|e| at.offset(e.dx.into(), e.dy.into()));
    near.filter(|p| g.world.inside(*p)).map(|p| g.world.resource[g.world.idx(p)]).filter(|r| r >> 4 == kind).map(|r| i64::from(r & 15)).sum()
}

impl Body {
    /// A spell that brings something, if there is mana for it.
    pub(super) fn bless(&mut self, g: &Game, magic: i32) {
        if magic < 20 || self.now < self.blessed + PAUSE || self.attackers > 0 {
            return;
        }
        let Some(own) = self.own(g) else { return };
        let Some(mil) = &own.mil else { return };
        let me = self.player;
        let mana = g.players[usize::from(me) - 1].mana as i32;
        let cost = |k: u8| g.spell_cost(me, k);
        let fight = [spell::DEFENCE, spell::ATTACK, spell::SOLDIERS].map(cost).into_iter().min().unwrap_or(0);
        let kept = if self.curious { fight * scale(magic, 0, 100, 200) / 100 } else { 0 };
        let priests: Vec<(Id, Pos)> = mil
            .priests
            .iter()
            .filter(|p| g.unit(p.id).is_some_and(|u| u.uid == p.uid && !u.inside && u.spell.is_none()))
            .filter_map(|p| Some((p.id, g.entities.get(p.id)?.pos)))
            .filter(|p| g.world.owner_at(p.1) == me)
            .collect();
        let Some(&(_, somewhere)) = priests.first() else { return };
        let mut found: Option<(i64, u8, Pos)> = None;
        for k in 0..8 {
            let price = cost(k);
            if price <= 0 || price + kept > mana {
                continue;
            }
            let Some((value, at)) = self.blessing(g, own, k, somewhere) else { continue };
            let part = value / i64::from(price);
            if part >= LEAST && found.is_none_or(|f| part > f.0) {
                found = Some((part, k, at));
            }
        }
        let Some((_, spell, at)) = found else { return };
        let Some(&(priest, _)) = priests.iter().min_by_key(|p| (p.1.dist(at), p.0)) else { return };
        self.blessed = self.now;
        self.order(Command::CastSpell { priest, spell, at });
    }

    /// What a spell would bring now, and where.
    fn blessing(&self, g: &Game, own: &PlayerAi, k: u8, somewhere: Pos) -> Option<(i64, Pos)> {
        let me = self.player;
        let tribe = g.tribe_of(me);
        let (radius, most) = g.spell_size(tribe, k);
        let most = i64::from(most);
        let built = |types: &'static [u16]| {
            let all = own.census.buildings.iter().filter(move |x| x.built && types.contains(&x.btype));
            all.filter_map(|x| Some((x.pos, g.entities.building(x.id)?)))
        };
        let works_at = |(pos, x): (Pos, &Building)| pos.offset(x.work_center.0, x.work_center.1);
        match folk::effect(tribe, k) {
            // some boards, stones, iron, gold, weapons and tools
            Effect::Of(_, spell::GIFT) => Some((most.min(8) * 80, somewhere)),
            Effect::Of(_, spell::CONVERT_GOODS) => {
                let (from, to) = g.converted_goods(tribe);
                let gain = worth(own, to) - worth(own, from);
                let left = i64::from(own.census.stock(from)) - spare(from);
                if gain <= 0 || left <= 0 {
                    return None;
                }
                let pile = |e: &wusel_game::entity::Entity| match &e.kind {
                    Kind::Pile(p) if e.alive && e.owner == me && p.good == from => {
                        let stock = matches!(p.role, PileRole::Anywhere | PileRole::Storage | PileRole::Trade);
                        Some((e.pos, i64::from(p.available()))).filter(|x| stock && x.1 > 0)
                    }
                    _ => None,
                };
                let piles: Vec<(Pos, i64)> = g.entities.iter().filter_map(pile).collect();
                let near = |at: Pos| piles.iter().filter(|p| p.0.dist(at) <= radius).map(|p| p.1).sum::<i64>();
                best(piles.iter().map(|p| p.0), |at| near(at).min(most).min(left) * gain)
            }
            Effect::Of(0, spell::FOOD) => {
                // where somebody fishes and there is not much left
                let water = |at: Pos| {
                    let near = Spiral::get().up_to(radius as usize).iter().map(|e| at.offset(e.dx.into(), e.dy.into()));
                    near.filter(|p| g.world.inside(*p) && g.world.ground[g.world.idx(*p)] >> 4 == 0).count() as i64
                };
                let value = |at: Pos| if lies(g, at, radius, FISH) < 30 { most.min(water(at)) * worth(own, good::FISH) / 2 } else { 0 };
                best(built(&[b::FISHERHUT]).map(works_at), value)
            }
            Effect::Of(1, spell::FOOD) => best(built(&[7]).map(works_at), |_| most * worth(own, good::MEAT)),
            Effect::Of(2, spell::FOOD) => {
                let grows = |e: &wusel_game::entity::Entity| matches!(&e.kind, Kind::Deco(d) if is_crop(d.obj) && d.stage < STAGE_RIPE);
                let crops: Vec<Pos> = g.entities.iter().filter(|e| e.alive && grows(e) && g.world.owner_at(e.pos) == me).map(|e| e.pos).collect();
                let near = |at: Pos| crops.iter().filter(|c| c.dist(at) <= radius).count() as i64;
                best(built(&[11, 35, 36, 82, b::RICEFARM]).map(works_at), |at| near(at) * 5)
            }
            Effect::Of(4, spell::FOOD) => {
                let food = |x: &Building| {
                    let piles = x.piles.iter().filter_map(|p| g.entities.pile(*p));
                    piles.filter(|p| p.role == PileRole::Deliver && FOOD.contains(&p.good)).map(|p| (p.good, p.amount + p.coming)).next()
                };
                let mines: Vec<(Pos, i64)> = built(&[b::STONEMINE, b::IRONMINE, b::GOLDMINE, b::COALMINE, b::SULFURMINE])
                    .filter_map(|(pos, x)| Some((pos, food(x)?)))
                    .filter(|m| m.1.1 <= 2)
                    .map(|(pos, (good, n))| (pos, (8 - i64::from(n)) * worth(own, good)))
                    .collect();
                best(mines.iter().map(|m| m.0), |at| mines.iter().filter(|m| m.0.dist(at) <= radius).map(|m| m.1).sum())
            }
            Effect::Of(0, spell::SPECIAL) => {
                // a mine that will be empty soon
                let kind = |t: u16| match t {
                    b::COALMINE => 1,
                    b::IRONMINE => 2,
                    b::GOLDMINE => 3,
                    b::SULFURMINE => 4,
                    _ => 5,
                };
                let poor = built(&[b::STONEMINE, b::IRONMINE, b::GOLDMINE, b::COALMINE, b::SULFURMINE]);
                best(poor.filter(|(pos, x)| (5..50).contains(&lies(g, *pos, 4, kind(x.btype)))).map(|m| m.0), |_| most * 10)
            }
            Effect::Of(2, spell::SPECIAL) => {
                let cutters = built(&[b::STONECUTTERHUT]).map(works_at);
                best(cutters, |at| if lies(g, at, 15, SURFACE_STONE) < 40 { most * 9 * worth(own, good::STONE) / 3 } else { 0 })
            }
            Effect::Forest => best(built(&[b::WOODCUTTERHUT]).map(works_at), |_| most * worth(own, good::LOG) / 2),
            // dark land under own buildings becomes green again
            Effect::Of(_, spell::TERRAIN) => {
                if !(1..=g.players.len() as u8).any(|p| g.tribe_of(p) == DARK_TRIBE) {
                    return None;
                }
                let dark = |p: &Pos| g.world.flags[g.world.idx(*p)] & flag::DARK != 0;
                let lost: Vec<Pos> = own.census.buildings.iter().map(|x| x.pos).filter(dark).collect();
                best(lost.iter().copied(), |at| lost.iter().filter(|p| p.dist(at) <= radius).count() as i64 * 200)
            }
            _ => None,
        }
    }
}
