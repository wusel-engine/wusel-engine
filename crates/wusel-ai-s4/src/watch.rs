// SPDX-License-Identifier: GPL-3.0-or-later

//! Looks after what runs: who digs, builds and carries, which tools are made, who gets the food,
//! and what the barracks train.

use serde::{Deserialize, Serialize};
use crate::architect::{tool_of, waiting};
use crate::board::{Board, News};
use crate::order::b;
use crate::place::is_tower;
use crate::view::View;
use crate::SECOND;
use wusel_game::game::{Command, Game};
use wusel_game::grid::Pos;
use wusel_game::ids::{good, settler};

/// Tools somebody of the town may need, the most urgent first.
const TOOLS: [u8; 8] = [good::AXE, good::PICKAXE, good::SAW, good::SCYTHE, good::ROD, good::HAMMER, good::SHOVEL, good::BOW];

/// What each mine likes best, and who makes it.
const MEALS: [(u16, u8, u16); 4] = [
    (b::COALMINE, good::BREAD, b::BAKERY),
    (b::STONEMINE, good::BREAD, b::BAKERY),
    (b::GOLDMINE, good::FISH, b::FISHER),
    (b::IRONMINE, good::MEAT, b::SLAUGHTER),
];

/// RobS4, 31 December: bread goes to coal and stone and nowhere else, meat only to iron, fish to gold and iron
/// (and to coal when there is no other way, see [`fish_to_spare`]).
fn goes(btype: u16, food: u8) -> bool {
    match food {
        good::BREAD => matches!(btype, b::COALMINE | b::STONEMINE),
        good::MEAT => btype == b::IRONMINE,
        _ => btype != b::STONEMINE,
    }
}

/// Whether the coal mines may have fish: the fishers' huts fill up, there are carriers enough, and coal is short.
fn fish_to_spare(g: &Game, v: &View) -> bool {
    let huts: Vec<u32> = v.houses.iter().filter(|h| h.built && h.btype == b::FISHER).map(|h| g.output_total(h.id)).collect();
    let full = !huts.is_empty() && huts.iter().sum::<u32>() >= 5 * huts.len() as u32;
    full && v.idle >= 15 && v.has(good::COAL) < 4
}

/// RobS4, 2 January: at the start the bread piles up at the stone mines while the coal mines go without. So until the
/// seventh bakery bakes, the stone mines get only the fish that gold and iron leave, and bread after that; never more than they need soon.
/// 0: no meal at all for now.
fn stone_meal(g: &Game, v: &View) -> u8 {
    let least = |t: u16, goods: &[u8]| v.houses.iter().filter(|h| h.built && h.btype == t).map(|h| goods.iter().map(|x| lies_in(g, h.id, *x)).sum::<u32>()).min();
    let lies = least(b::STONEMINE, &[good::BREAD, good::FISH]).unwrap_or(0);
    if v.has(good::STONE) > 40 || lies >= 3 {
        return 0;
    }
    // (and even then only when there is coal enough, or when stones are rare)
    if v.built(b::BAKERY) >= 7 && (v.has(good::COAL) >= 15 || v.has(good::STONE) < 15) {
        return good::BREAD;
    }
    let fed = least(b::GOLDMINE, &[good::FISH]).unwrap_or(9) >= 2 && (v.built(b::SLAUGHTER) > 0 || least(b::IRONMINE, &[good::FISH]).unwrap_or(9) >= 2);
    if v.has(good::FISH) >= 4 && fed {
        return good::FISH;
    }
    // (no fish to spare and hardly a stone left: a little bread is better than a town that stands still)
    if lies == 0 && v.has(good::STONE) < 8 { good::BREAD } else { 0 }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Watch {
    /// What is set only once.
    begun: bool,
    /// Pioneers are to go somewhere.
    pub pioneers: bool,
    /// Diggers and builders that have been asked for in the opening.
    asked: [i32; 2],
    /// When the smelter was stopped for the coal that lies there; 0 once it works again.
    stopped: Option<u32>,
}

impl Watch {
    pub fn look(&mut self, g: &Game, v: &View, board: &mut Board, orders: &mut Vec<Command>) {
        let player = v.player;
        let me = &g.players[usize::from(player) - 1];
        if !std::mem::replace(&mut self.begun, true) {
            // (it sees the whole map: its geologists carry goods, as RobS4 does it)
            if v.geologists > 0 {
                orders.push(Command::WantSpecialists { player, stype: wusel_game::specialists::GEOLOGIST, delta: -(v.geologists as i16) });
            }
            // (only bows, as RobS4 does it; whoever had the seat before may have ordered every weapon by itself)
            orders.push(Command::SetAutoWeapons { player, on: true });
            for (weapon, percent) in [(good::SWORD, 0), (good::BOW, 100)] {
                orders.push(Command::SetWeaponPercent { player, good: weapon, percent });
            }
        }
        // A meal it likes best lasts a mine five times as long as any other. So it gets nothing else,
        // unless nobody makes that yet.
        let need = fish_to_spare(g, v);
        let stone = stone_meal(g, v);
        for (btype, best, maker) in MEALS {
            for food in [good::FISH, good::BREAD, good::MEAT] {
                let weight = match btype {
                    b::STONEMINE => if stone == food { 100 } else { 0 },
                    _ if !goes(btype, food) => 0,
                    b::COALMINE if food == good::FISH => if need { 100 } else { 0 },
                    // (as long as there is no meat, the fish goes to the iron)
                    b::IRONMINE if v.built(maker) == 0 && v.has(best) == 0 && v.has(good::FISH) > 0 => if food == good::FISH { 100 } else { 0 },
                    _ if food == best || v.built(maker) == 0 && v.has(best) == 0 => 100,
                    _ if v.has(food) > 20 => 20,
                    _ => 0,
                };
                if me.supply.get(&(btype, food)) != Some(&weight) {
                    orders.push(Command::SetSupplyWeight { player, btype, good: food, weight });
                }
            }
        }
        // (a house gets its worker only from the carriers above this number)
        let count = if v.homes().any(|h| h.built) { 12 } else { 8 };
        if me.min_carriers != count {
            orders.push(Command::SetMinCarriers { player, count });
        }
        crate::ground::fill(g, v, orders);
        if v.idle < 10 {
            board.say(News::FewCarriers, g.tick + 10 * SECOND);
        }

        // diggers and builders by what there is to do
        let sites = v.sites().count() as i32;
        let digging = v.sites().filter(|h| h.to_level > 0).count() as i32;
        let spare = v.spare() - 8;
        // (before the first home is ready, the houses need the few people there are)
        let opened = v.built(b::TOOLSMITH) > 0;
        let settled = v.homes().any(|h| h.built);
        // (the toolsmith needs a hammer himself, and without him nobody ever gets another one)
        let smith = v.houses.iter().any(|h| h.btype == b::TOOLSMITH && h.manned);
        let mut people = |stype: u16, want: i32, has: u32, asked: i16, tool: u8, kept: i32| {
            let more = (want - has as i32 - i32::from(asked)).min(v.has(tool) as i32 - i32::from(asked) - kept).min(spare);
            if more > 0 {
                orders.push(Command::WantSpecialists { player, stype, delta: more.min(4) as i16 });
            }
        };
        if !opened {
            // (all at once, and each asked for only once: whoever is on his way to his tool is neither one nor the other)
            for (k, stype, want, has, tool, kept) in [
                (0, settler::DIGGER, 20, v.diggers, good::SHOVEL, 0),
                (1, settler::BUILDER, 15, v.builders, good::HAMMER, i32::from(!smith)),
            ] {
                if self.asked[k] == 0 {
                    self.asked[k] = has as i32;
                }
                let free = v.has(tool) as i32 - kept;
                let more = (want - self.asked[k]).min(free).min((v.idle as i32 - 4).max(0));
                if more > 0 {
                    self.asked[k] += more;
                    orders.push(Command::WantSpecialists { player, stype, delta: more as i16 });
                }
            }
        } else {
            people(settler::DIGGER, (6 + 4 * digging).min(if settled { 30 } else { 8 }), v.diggers, me.want_diggers, good::SHOVEL, 0);
            people(settler::BUILDER, (8 + 3 * sites).min(if settled { 26 } else { 11 }), v.builders, me.want_builders, good::HAMMER, i32::from(!smith));
        }

        // tools: for whoever waits for one, and one of those that are needed next
        if v.built(b::TOOLSMITH) > 0 {
            // (he takes all that is ordered in turn: so only the most urgent ones are, or the shovels keep the
            // pickaxes waiting that bring the stones)
            let mut urgent = 0;
            for tool in TOOLS {
                // (whoever is built already waits for his tool, and one more of each fills the ground before the
                // toolsmith: eight pieces lie there, and then he stands still while the mines need pickaxes)
                let next = i32::from(tool == good::PICKAXE && v.sites().any(|h| tool_of(g, v, h.btype) == Some(tool)));
                let reserve = match tool {
                    good::AXE | good::SCYTHE | good::ROD if v.count(b::COALMINE) >= 2 => 0,
                    good::HAMMER => i32::from(v.builders < 15),
                    // (many mines come at once later on, and he has time now: RobS4 always has some ready)
                    good::PICKAXE => 2,
                    good::AXE if v.count(b::WOODCUTTER) >= 18 => 0,
                    good::SHOVEL if v.idle_diggers > 5 => 0,
                    good::AXE | good::SCYTHE | good::ROD => 1,
                    good::SHOVEL => i32::from((v.diggers as i32) < if v.count(b::WOODCUTTER) >= 14 { 30 } else { 14 }) * 2,
                    _ => 0,
                };
                let count = (waiting(g, v, tool) + next.max(reserve) - v.has(tool) as i32).clamp(0, 6) as u8;
                let count = if v.count(b::WOODCUTTER) + v.count(b::SAWMILL) < 19 {
                    // (axes and saws for 14 woodcutters and 5 sawmills before all others)
                    let still = |most: usize, t: u16| (most.saturating_sub(v.count(t)) as i32 + waiting(g, v, tool) - v.has(tool) as i32).clamp(0, 6) as u8;
                    match tool {
                        // (a saw for three woodcutters each, when these are there)
                        good::SAW => still(if v.count(b::WOODCUTTER) >= 14 { 6 } else { ((v.count(b::WOODCUTTER) + 1) / 3).min(5) }, b::SAWMILL),
                        // (no more than two axes ahead: they would lie there while pickaxes for the stones are missing)
                        good::AXE => still(14, b::WOODCUTTER).min((waiting(g, v, tool) + 2 - v.has(tool) as i32).clamp(0, 6) as u8),
                        good::PICKAXE if v.count(b::WOODCUTTER) >= 8 => still(8, b::STONECUTTER).min((waiting(g, v, tool) + 2 - v.has(tool) as i32).clamp(0, 6) as u8),
                        // (the ore of the start is enough for twelve tools)
                        _ => (waiting(g, v, tool) - v.has(tool) as i32).clamp(0, 1) as u8,
                    }
                } else {
                    // (RobS4: a shovel for the pioneers now and then, when nobody waits for a tool)
                    let spare = tool == good::SHOVEL && self.pioneers && v.has(tool) == 0 && urgent == 0;
                    count.max(u8::from(spare))
                };
                let count = if urgent < 9 || waiting(g, v, tool) > v.has(tool) as i32 { count } else { 0 };
                urgent += i32::from(count > 0);
                if me.tool_orders.get(usize::from(tool)).is_some_and(|had| *had != count) {
                    orders.push(Command::SetToolOrder { player, good: tool, count });
                }
            }
        }

        // the toolsmith gets iron and coal before the weaponsmiths as long as somebody waits for a tool
        // (RobS4, 31 December: he never stands still, so most of the iron and always some coal go to him)
        let asked = TOOLS.iter().any(|t| waiting(g, v, *t) > v.has(*t) as i32) || me.tool_orders.iter().any(|n| *n > 0);
        let wanted = v.built(b::TOOLSMITH) > 0 && asked;
        let plenty = Plenty::of(v);
        let less = if wanted { 10 } else { 80 };
        // (as long as he waits for coal nobody else gets much of it, and no more iron than he can work up)
        let scarce = wanted && v.has(good::COAL) < 6;
        let gold = if scarce { 0 } else { 40 };
        let iron = if scarce && v.has(good::IRONBAR) >= 4 { 0 } else { 80 };
        // (RobS4, 1 January: the smelter and the toolsmith work at the same time. When the ore of the start is used up and the
        // toolsmith has too little coal, the smelter is stopped once for a moment, and what lies there can be fetched.)
        if v.count(b::TOOLSMITH) > 0 {
            let of = |t: u16| v.houses.iter().filter(move |h| h.btype == t && h.built);
            let lie = |t: u16, what: u8| of(t).map(|h| lies_in(g, h.id, what)).sum::<u32>();
            match self.stopped {
                None if v.built(b::SMELTIRON) > 0 && v.built(b::TOOLSMITH) > 0 && me.produced[usize::from(good::COAL)] == 0 => {
                    let used_up = v.has(good::IRONORE) + lie(b::SMELTIRON, good::IRONORE) == 0;
                    let lacks = lie(b::TOOLSMITH, good::COAL) + v.has(good::COAL) < lie(b::TOOLSMITH, good::IRONBAR) + v.has(good::IRONBAR);
                    // (nobody carries coal to a house where some lies still)
                    let low = lie(b::TOOLSMITH, good::COAL) == 0;
                    if used_up && lacks && low && lie(b::SMELTIRON, good::COAL) > 0 {
                        orders.extend(of(b::SMELTIRON).map(|h| Command::SetWorking { id: h.id, on: false }));
                        self.stopped = Some(g.tick);
                    }
                }
                Some(at) if at > 0 && (lie(b::SMELTIRON, good::COAL) == 0 || g.tick >= at + 30 * SECOND) => {
                    orders.extend(of(b::SMELTIRON).map(|h| Command::SetWorking { id: h.id, on: true }));
                    self.stopped = Some(0);
                }
                _ => {}
            }
        }
        for (btype, good, weight) in [
            (b::TOOLSMITH, good::IRONBAR, 100), (b::TOOLSMITH, good::COAL, 100), (b::WEAPONSMITH, good::IRONBAR, less), (b::WEAPONSMITH, good::COAL, if plenty == Plenty::Weapons { less.min(20) } else { less }),
            (b::SMELTGOLD, good::COAL, if wanted { gold } else if plenty == Plenty::Gold { 20 } else { 80 }), (b::SMELTIRON, good::COAL, if plenty == Plenty::Weapons { iron.min(20) } else { iron }),
        ] {
            if me.supply.get(&(btype, good)).is_some_and(|w| *w != weight) {
                orders.push(Command::SetSupplyWeight { player, btype, good, weight });
            }
        }

        // A site that comes first keeps all others waiting for their material. So only those may that
        // everything else hangs on: the smelter and the toolsmith, then the first mines for them.
        let brings = |t: u16| match t {
            b::SMELTIRON | b::TOOLSMITH | b::COALMINE | b::IRONMINE => v.built(t) == 0,
            _ => false,
        };
        // (with few stones left those who bring new ones come before everybody else: every other hut that
        // got its share first would stand unfinished)
        let short = v.has(good::STONE) < 20 && v.sites().any(|h| matches!(h.btype, b::STONECUTTER | b::STONEMINE) && h.lacks != [0, 0]);
        // (nobody left to carry: then nothing goes on before there are more people)
        let few = v.built(b::SAWMILL) >= 3 && v.spare() < 5 && !v.homes().any(|h| h.inside > 0);
        let dry = v.has(good::STONE) == 0 && v.idle_diggers + 3 > v.diggers;
        let first = |t: u16| if dry && is_tower(t) && !v.sites().any(|h| matches!(h.btype, b::STONECUTTER | b::STONEMINE)) { true } else if few && b::HOMES.contains(&t) { true } else if short { matches!(t, b::STONECUTTER | b::STONEMINE) } else { brings(t) };
        // (as long as it is being levelled it takes nothing, and all others would wait for it)
        let takes = |h: &crate::view::House| h.to_level == 0 && h.lacks != [0, 0];
        let first = |h: &crate::view::House| takes(h) && first(h.btype) || board.has(News::Hurry(h.pos));
        orders.extend(v.sites().filter(|h| first(h) != h.first).map(|h| Command::SitePriority { id: h.id }));

        if let Some(barracks) = v.houses.iter().find(|h| h.btype == b::BARRACKS && h.built) {
            let has = &g.mil.players[usize::from(player) - 1].recruit;
            // (RobS4, 31 December: only the best ones, they are worth far more in a fight. Where nobody can dig
            // for gold the others are better than none)
            let poor = v.has(good::GOLDBAR) == 0 && v.count(b::GOLDMINE) == 0;
            for (weapon, first, best) in [(good::SWORD, 0u8, 2u8), (good::BOW, 3, 5)] {
                for (slot, want) in [(best, 10u8), (first, if poor && v.has(weapon) > 12 { 2 } else { 0 })] {
                    let now = has[usize::from(slot)];
                    if (want == 0 && now > 0) || now < want.div_ceil(2) {
                        orders.push(Command::RecruitOrder { id: barracks.id, slot, delta: i16::from(want) - i16::from(now) });
                    }
                }
            }
        }
    }
}

pub fn far_from_enemies(g: &Game, player: u8, at: Pos) -> bool {
    let theirs = |i: usize| g.enemies(player, g.world.owner[i]);
    !(0..g.world.owner.len()).step_by(7).any(|i| theirs(i) && g.world.pos(i).dist(at) < 60)
}

/// The best soldiers take a weapon and two bars of gold each: which of the two piles up while the other is lacking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plenty {
    Neither,
    Gold,
    Weapons,
}

impl Plenty {
    pub fn of(v: &View) -> Plenty {
        let (gold, weapons) = (v.has(good::GOLDBAR), v.has(good::SWORD) + v.has(good::BOW));
        let much = 4;
        if gold > 2 * much + 2 * weapons {
            Plenty::Gold
        } else if 2 * weapons > 2 * much + gold {
            Plenty::Weapons
        } else {
            Plenty::Neither
        }
    }
}

/// So much of it lies ready in a house that uses it.
pub fn lies_in(g: &Game, id: wusel_game::entity::Id, good: u8) -> u32 {
    let piles = g.entities.building(id).map_or(&[][..], |x| &x.piles);
    piles.iter().filter_map(|p| g.entities.pile(*p)).filter(|p| p.good == good && p.role == wusel_game::entity::PileRole::Deliver).map(|p| u32::from(p.amount + p.coming)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_meal_goes_where_it_belongs() {
        let mines = [b::COALMINE, b::STONEMINE, b::GOLDMINE, b::IRONMINE];
        let to = |food: u8| mines.map(|m| goes(m, food));
        assert_eq!(to(good::BREAD), [true, true, false, false]);
        assert_eq!(to(good::MEAT), [false, false, false, true]);
        assert_eq!(to(good::FISH), [true, false, true, true]);
    }
}
