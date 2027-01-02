// SPDX-License-Identifier: GPL-3.0-or-later
//! Tools and the hands that hold them: what the toolsmith makes next, and how many of the carriers become diggers and
//! builders.

use super::PlayerAi;
use super::desk::Desk;
use super::eco::{EcoAi, Entry, Goal, b, gd, prod};
use super::steer::has_plenty;
use crate::entity::Kind;
use crate::game::{Command, Game};
use crate::ids::{good, settler};
use crate::specialists::PIONEER;

/// What the toolsmith is asked for: the tools of the trades, and those of diggers and builders.
const TOOLS: [u8; 8] = [good::AXE, good::HAMMER, gd::PICKAXE, good::SHOVEL, gd::SAW, gd::SCYTHE, gd::ROD, good::BOW];
/// Tools of a kind for buildings that a plan wants and that have no place yet.
const TOOLS_AHEAD: usize = 3;
/// So much room is left beside them in the toolsmith's house: when it is full he makes nothing at all, not even what
/// somebody waits for.
const ROOM_FOR_TOOLS: u32 = 3;
/// Sites for which it wants builders and diggers, two and one and a half for each.
const MOST_MANNED: usize = 25;
/// More of them only with so many carriers above those the town needs.
const SOME: usize = 15;
/// With fewer diggers or builders than this nothing gets built.
pub(super) const FEW_HANDS: i32 = 5;
/// So many diggers it calls at once while its stores are full: every site waits for them first.
const MOST_DIGGERS: i32 = 22;
/// The diggers and builders the original's wants, however much there is to do.
const USUAL: [i32; 2] = [10, 15];

/// The place in [`TOOLS`] of what whoever works in a building needs.
fn tool_for(btype: u16) -> Option<usize> {
    prod(btype).and_then(|p| TOOLS.iter().position(|t| *t == p.tool))
}

/// Somebody has it for his trade.
fn of_a_trade(k: &usize) -> bool {
    ![good::HAMMER, good::SHOVEL, good::BOW].contains(&TOOLS[*k])
}

impl EcoAi {
    /// Orders tools for those who are to work in its next buildings. True as long as somebody waits for one so
    /// urgently that no others are made (all of them are made in turn): a miner for his pickaxe, with a plan anybody.
    pub(super) fn order_tools(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) -> bool {
        let mut need = [0u32; TOOLS.len()];
        let sites = self.entries.iter().filter_map(|(_, e)| if let Entry::Site(s) = e { tool_for(s.btype) } else { None });
        sites.for_each(|k| need[k] += 1);
        // (a house that was ready before there was a toolsmith stands empty until somebody thinks of it)
        if pa.sturdy(g) {
            Self::empty_houses(g, pa).filter_map(|x| tool_for(x.btype)).for_each(|k| need[k] += 1);
        }
        let short = |k: usize| need[k].saturating_sub(pa.census.stock(TOOLS[k]));
        let waits = match pa.follows_a_plan() {
            true => (0..TOOLS.len()).filter(of_a_trade).any(|k| short(k) > 0),
            false => pa.sturdy(g) && (0..TOOLS.len()).any(|k| TOOLS[k] == gd::PICKAXE && short(k) > 0),
        };
        // (if nothing the plan wants waits for its own, some are made ahead)
        if pa.follows_a_plan() && !waits {
            self.tools_ahead(g, pa, &mut need);
        }
        if let Some(first) = self.first_tool(g, player, pa) {
            self.order_the_first(g, player, first);
        } else if pa.census.built(b::TOOLSMITH) > 0 {
            let orders = g.players[usize::from(player) - 1].tool_orders.clone();
            for (need, tool) in need.into_iter().zip(TOOLS) {
                let count = need.saturating_sub(pa.census.stock(tool)).min(99) as u8;
                let now = orders.get(usize::from(tool)).copied().unwrap_or(0);
                let can_wait = if matches!(tool, good::HAMMER | good::SHOVEL) { waits } else { pa.follows_a_plan() };
                if count > now || can_wait && count < now {
                    g.ai_cmd(player, Command::SetToolOrder { player, good: tool, count });
                }
            }
        } else if !pa.follows_a_plan()
            && self.count_all(pa, b::SMELTIRON) > 0
            && self.count_all(pa, b::TOOLSMITH) == 0
            && !self.requests.iter().any(|r| matches!(r.goal, Goal::Near { btype: b::TOOLSMITH, .. }))
        {
            let at = Self::mean_pos(pa, b::SMELTIRON).unwrap_or(pa.base);
            self.request(Goal::Near { btype: b::TOOLSMITH, at });
        }
        waits
    }

    /// With a plan: tools for what it wants next and what has no place yet, and one of each trade, as long as those
    /// nobody asked for leave room at the toolsmith's.
    fn tools_ahead(&self, g: &Desk, pa: &PlayerAi, need: &mut [u32; TOOLS.len()]) {
        let mut lie = [0u32; TOOLS.len()];
        for bl in pa.census.buildings.iter().filter(|x| x.built && x.btype == b::TOOLSMITH) {
            for p in g.entities.building(bl.id).iter().flat_map(|x| &x.piles).filter_map(|p| g.entities.pile(*p)) {
                if let Some(k) = TOOLS.iter().position(|t| *t == p.good) {
                    lie[k] += u32::from(p.amount);
                }
            }
        }
        let unasked: u32 = (0..lie.len()).map(|k| lie[k].saturating_sub(need[k])).sum();
        let smiths = pa.census.built(b::TOOLSMITH) as u32;
        let mut room = (smiths * (g.numbers().pile as u32).saturating_sub(ROOM_FOR_TOOLS)).saturating_sub(unasked);
        let mut one_more = |k: usize| {
            let there = need[k] < pa.census.stock(TOOLS[k]);
            if !there && room == 0 {
                return;
            }
            room -= u32::from(!there);
            need[k] += 1;
        };
        for &(t, n) in pa.steer.iter().flat_map(|s| &s.wants) {
            let more = usize::from(n).saturating_sub(self.count_all(pa, t)).min(TOOLS_AHEAD);
            if let Some(k) = tool_for(t) {
                (0..more).for_each(|_| one_more(k));
            }
        }
        (0..TOOLS.len()).filter(of_a_trade).for_each(one_more);
    }

    /// Carriers become diggers and builders, and carriers again when nobody else has time to carry.
    /// `others_wait`: somebody needs a tool more urgently.
    pub(super) fn call_hands(g: &mut Desk, player: u8, pa: &PlayerAi, others_wait: bool) {
        let census = &pa.census;
        let smith = census.built(b::TOOLSMITH) > 0;
        // (one that keeps going wants them by its sites, unless a handful of people has better things to do)
        let skill = pa.skill_if_sturdy(g);
        let by_sites = skill.diggers > 0;
        let all_busy = skill.people > 0 && Self::all_busy(g, player, pa);
        let few = |pa| (census.settlers(settler::CARRIER) as usize) < Self::carriers_needed(pa) + SOME;
        let [diggers, builders] = if !by_sites || all_busy || few(pa) {
            USUAL
        } else {
            let sites = if Self::few_people(g, player, pa) { 0 } else { census.sites().min(MOST_MANNED) as i32 };
            [(sites * 3 / 2).max(skill.diggers), (sites * 2).max(skill.builders)]
        };
        let plenty = by_sites && has_plenty(g, player, pa, skill);
        // (two hammers stay where they are)
        for (stype, tool, all, stay) in [(settler::DIGGER, good::SHOVEL, diggers, 0), (settler::BUILDER, good::HAMMER, builders, 2)] {
            let digs = stype == settler::DIGGER;
            let have = census.settlers(stype) as i32;
            let owner = &g.players[usize::from(player) - 1];
            let asked = if digs { owner.want_diggers } else { owner.want_builders };
            if smith {
                // (the original's count those they have twice, and never get more than half of what they want)
                let lacks = if by_sites { (all - have).max(0) } else { all - 2 * have };
                // (pioneers want shovels, too; those of one that plays as the original's get what is left over: `EcoAi::pioneers`)
                let pioneers = if digs && by_sites { (skill.pioneers - census.settlers(PIONEER) as i32).max(0) } else { 0 };
                let count = (lacks + pioneers).clamp(0, 99) as u8;
                if owner.tool_orders[usize::from(tool)] < count && (!others_wait || have < FEW_HANDS) {
                    g.ai_cmd(player, Command::SetToolOrder { player, good: tool, count });
                }
            }
            if all_busy && have > all && asked == 0 {
                g.ai_cmd(player, Command::WantSpecialists { player, stype, delta: -((have - all).min(5) as i16) });
            }
            // (it lets no tools lie about while it lacks people for them, and while the stores are full a digger is
            // worth more than another carrier)
            let most = match by_sites {
                true if digs && plenty => all.max(MOST_DIGGERS),
                true => all,
                false if smith => all - have,
                false => 7,
            };
            if have < most && asked <= 0 {
                let lie = Self::lying(g, player, tool) - stay;
                if lie > 0 {
                    let at_once = if digs && plenty { most - have } else { 5 };
                    g.ai_cmd(player, Command::WantSpecialists { player, stype, delta: lie.min(at_once) as i16 });
                }
            }
        }
    }

    /// So many of a good lie in its heaps, also those somebody is on the way to: he is no builder yet, either.
    fn lying(g: &Game, player: u8, good: u8) -> i32 {
        let pile = |e: &crate::entity::Entity| match &e.kind {
            Kind::Pile(p) if e.alive && e.owner == player && p.good == good && super::Census::counts(p.role) => i32::from(p.amount),
            _ => 0,
        };
        g.entities.iter().map(pile).sum()
    }
}
