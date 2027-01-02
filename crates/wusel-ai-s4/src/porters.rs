// SPDX-License-Identifier: GPL-3.0-or-later

//! RobS4's trick with the saboteurs: when nothing more fits in front of the toolsmith, saboteurs fetch the
//! pickaxes there and become carriers again. What they held then lies somewhere else, and he goes on.

use serde::{Deserialize, Serialize};
use crate::SECOND;
use crate::architect::waiting;
use crate::order::b;
use crate::view::View;
use wusel_game::game::{Command, Game};
use wusel_game::ids::good;
use wusel_game::specialists::SABOTEUR;

/// So many tools lie in front of a toolsmith when it is time.
const FULL: i32 = 7;

#[derive(Default, Serialize, Deserialize)]
pub struct Porters {
    asked: u32,
}

impl Porters {
    /// His other trick, for the very beginning: they carry the first pickaxes to the stonecutters' huts while
    /// these are still being built, and become carriers there. Whether that time is still going on.
    pub fn first(&mut self, g: &Game, v: &View, orders: &mut Vec<Command>) -> bool {
        let most = 5;
        if v.built(b::TOOLSMITH) > 0 || g.tick > 10 * 60 * SECOND {
            return false;
        }
        let huts: Vec<_> = v.houses.iter().filter(|h| h.btype == b::STONECUTTER && !h.manned).collect();
        let ids: Vec<_> = g.entities.of(v.player).filter(|e| e.alive && e.owner == v.player && g.on_map(e.id) && g.entities.settler(e.id).is_some_and(|s| s.stype == SABOTEUR)).map(|e| (e.id, e.pos, g.entities.settler(e.id).is_some_and(|s| s.is_idle()))).collect();
        // (each stays at the hut he has come to, the others go to those where nobody waits yet)
        let at_hut = |at: wusel_game::grid::Pos| huts.iter().position(|h| at.dist(h.pos) <= 7);
        let mut served: Vec<usize> = ids.iter().filter_map(|x| at_hut(x.1)).collect();
        for (id, at, idle) in &ids {
            if let Some(k) = at_hut(*at) {
                // (RobS4, 1 January: a carrier again only just before the hut is ready, and he becomes its stonecutter at
                // once: the game takes the nearest pickaxe and the carrier nearest to it)
                let done = g.entities.building(huts[k].id).and_then(|x| x.site.as_ref()).is_none_or(|s| s.work_done * 100 >= s.work_total.max(1) * 94);
                if done {
                    orders.push(Command::DismissSpecialists { player: v.player, ids: vec![*id] });
                }
            } else if let Some(k) = (0..huts.len()).filter(|k| !served.contains(k)).min_by_key(|k| (huts[*k].pos.dist(*at), *k)) {
                served.push(k);
                if *idle {
                    orders.push(Command::MoveSpecialists { player: v.player, ids: vec![*id], to: huts[k].pos.offset(1, 4) });
                }
            } else {
                orders.push(Command::DismissSpecialists { player: v.player, ids: vec![*id] });
            }
        }
        let want = huts.len().min(most).min(v.has(good::PICKAXE) as usize);
        if ids.len() < want && self.asked + 20 * SECOND <= g.tick {
            self.asked = g.tick;
            orders.push(Command::WantSpecialists { player: v.player, stype: SABOTEUR, delta: (want - ids.len()) as i16 });
        }
        true
    }

    pub fn look(&mut self, g: &Game, v: &View, orders: &mut Vec<Command>) {
        if self.first(g, v, orders) {
            return;
        }
        let most = 3;
        let ids: Vec<_> = g.entities.of(v.player).filter(|e| e.alive && e.owner == v.player && g.on_map(e.id) && g.entities.settler(e.id).is_some_and(|s| s.stype == SABOTEUR)).map(|e| e.id).collect();
        // (whoever has his pickaxe goes back at once, a little away from the door)
        let away = |id: &wusel_game::entity::Id| v.houses.iter().filter(|h| h.btype == b::TOOLSMITH).all(|h| g.entities.get(*id).is_none_or(|e| e.pos.dist(h.pos) > 6));
        let smith = v.houses.iter().find(|h| h.btype == b::TOOLSMITH && h.built);
        let (near, far): (Vec<_>, Vec<_>) = ids.iter().copied().partition(|id| !away(id));
        if !far.is_empty() {
            orders.push(Command::DismissSpecialists { player: v.player, ids: far });
        }
        let Some(smith) = smith else { return };
        if !near.is_empty() {
            let to = smith.pos.offset(-4, 12);
            orders.push(Command::MoveSpecialists { player: v.player, ids: near, to });
        }
        let Some(house) = g.entities.building(smith.id) else { return };
        let piles = || house.piles.iter().filter_map(|p| g.entities.pile(*p));
        let tools = [good::AXE, good::PICKAXE, good::SAW, good::SCYTHE, good::ROD, good::HAMMER, good::SHOVEL, good::BOW];
        let all: i32 = piles().filter(|p| tools.contains(&p.good)).map(|p| p.amount as i32).sum();
        let picks: i32 = piles().filter(|p| p.good == good::PICKAXE).map(|p| p.amount as i32).sum();
        // (only with people to spare, and not those somebody waits for)
        let free = picks - waiting(g, v, good::PICKAXE);
        if all >= FULL && free > 0 && v.spare() > 15 && self.asked + 40 * SECOND < g.tick {
            self.asked = g.tick;
            orders.push(Command::WantSpecialists { player: v.player, stype: SABOTEUR, delta: free.min(most) as i16 });
        }
    }
}
