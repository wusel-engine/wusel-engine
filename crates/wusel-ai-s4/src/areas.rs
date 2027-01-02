// SPDX-License-Identifier: GPL-3.0-or-later

//! The working areas of those who fetch something. When little is left where somebody looks, he is
//! sent to where there is more; when there is nothing anywhere near, his house goes.

use serde::{Deserialize, Serialize};
use crate::SECOND;
use crate::board::{Board, News};
use crate::groups::Groups;
use crate::order::b;
use crate::place::{Land, Shore};
use crate::view::View;
use std::collections::BTreeMap;
use wusel_game::entity::Id;
use wusel_game::game::{Command, Game};
use wusel_game::grid::Pos;

/// After this time somebody's area is looked at again.
const AGAIN: u32 = 40 * SECOND;
/// How far away the middle of an area may be moved, in fields.
const REACH: i32 = 40;

#[derive(Default, Serialize, Deserialize)]
pub struct Areas {
    looked: BTreeMap<Id, u32>,
}

impl Areas {
    pub fn look(&mut self, g: &Game, v: &View, land: Option<&Land>, shore: Option<&Shore>, groups: &Groups, board: &mut Board, orders: &mut Vec<Command>) {
        self.looked.retain(|id, _| v.houses.iter().any(|h| h.id == *id));

        // (once each: the ground of his group)
        for h in v.houses.iter().filter(|h| h.built && h.btype == b::FORESTER) {
            let now = g.entities.building(h.id).map(|x| h.pos.offset(x.work_center.0, x.work_center.1));
            if let Some(x) = groups.ground(h.uid) && now != Some(x) && g.work_center(h.id, x) == Some(x) {
                orders.push(Command::SetWorkArea { id: h.id, at: x });
            }
        }
        // (the farmers get theirs at once, before they sow anywhere else)
        for h in v.houses.iter().filter(|h| h.built && h.btype == b::FARM) {
            let at = h.pos.offset(crate::ground::GRAIN_MIDDLE.0, crate::ground::GRAIN_MIDDLE.1);
            if g.entities.building(h.id).is_some_and(|x| x.work_center != crate::ground::GRAIN_MIDDLE) && g.work_center(h.id, at) == Some(at) {
                orders.push(Command::SetWorkArea { id: h.id, at });
            }
        }
        let theirs = |t: u16| matches!(t, b::WOODCUTTER | b::STONECUTTER | b::FISHER | b::WATERWORKS);
        let due = v.houses.iter().filter(|h| h.built && h.manned && theirs(h.btype) && self.looked.get(&h.id).is_none_or(|t| t + AGAIN <= g.tick));
        // (whoever waits longest, two at a time)
        let mut due: Vec<_> = due.collect();
        due.sort_by_key(|h| (self.looked.get(&h.id).copied().unwrap_or(0), h.id));
        for h in due.into_iter().take(2) {
            self.looked.insert(h.id, g.tick);
            let Some(now) = g.expected_of(h.id) else { continue };
            // (whoever clears the land goes on to the next trees, and at last his hut goes, too)
            if groups.wanderers.contains(&h.uid) {
                let middle = g.entities.building(h.id).map_or(h.pos, |x| h.pos.offset(x.work_center.0, x.work_center.1));
                let ripe = wusel_game::grid::Spiral::get().up_to(8).iter().map(|e| middle.offset(e.dx.into(), e.dy.into()));
                if ripe.filter(|p| g.world.inside(*p) && g.stands_at(g.world.idx(*p)) >> 4 == 7).count() >= 2 {
                    continue;
                }
                let (Some(land), Some(shore)) = (land, shore) else { continue };
                match groups.to_clear(g, v, land, shore, Some(h.pos)).and_then(|p| g.work_center(h.id, p)) {
                    Some(at) => orders.push(Command::SetWorkArea { id: h.id, at }),
                    None => orders.push(Command::Demolish { id: h.id }),
                }
                continue;
            }
            // (a woodcutter of a group begins right before his door, on the side of the common ground)
            if h.btype == b::WOODCUTTER
                && let Some(x) = groups.ground(h.uid)
                && let Some(info) = g.building_info(v.tribe, h.btype)
            {
                let door = h.pos.offset(info.door.0, info.door.1);
                let far = door.dist(x).max(1);
                let ahead = 5.min(far);
                let at = door.offset((x.x - door.x) * ahead / far, (x.y - door.y) * ahead / far);
                let radius = 8;
                let ripe = wusel_game::grid::Spiral::get().up_to(radius as usize).iter().map(|e| at.offset(e.dx.into(), e.dy.into()));
                let ripe = ripe.filter(|p| g.world.inside(*p) && g.stands_at(g.world.idx(*p)) >> 4 == 7).count();
                if ripe >= 2 && g.work_center(h.id, at) == Some(at) {
                    let now = g.entities.building(h.id).map(|b| h.pos.offset(b.work_center.0, b.work_center.1));
                    if now != Some(at) {
                        orders.push(Command::SetWorkArea { id: h.id, at });
                    }
                    continue;
                }
            }
            // (measured by the project: a waterworks looks for its water where the round is shortest, a fisher beside his door)
            let best = match h.btype {
                b::WATERWORKS => crate::ground::water(g, v, h.pos).map(|x| x.1),
                b::FISHER if now.left > 5 => Some((2, 0)),
                _ => None,
            };
            if let Some(d) = best {
                let at = h.pos.offset(d.0, d.1);
                if g.entities.building(h.id).is_some_and(|x| x.work_center != d) && g.work_center(h.id, at) == Some(at) {
                    orders.push(Command::SetWorkArea { id: h.id, at });
                }
                continue;
            }
            let few = if h.btype == b::WATERWORKS { 1 } else { 5 };
            if now.percent() >= (if h.btype == b::WOODCUTTER { 75 } else { 45 }) && now.left >= few {
                continue;
            }
            let own = g.entities.building(h.id).map_or((0, 0), |x| x.work_center);
            let mut best: Option<(u32, Pos)> = None;
            // (a woodcutter finds his next trees near his door, or his way eats the time)
            let (reach, step) = if h.btype == b::WOODCUTTER { (24, 4) } else { (REACH, 8) };
            let mut dy = -reach;
            while dy <= reach {
                let mut dx = -reach;
                while dx <= reach {
                    let at = h.pos.offset(dx, dy);
                    if (dx, dy) != own
                        && h.pos.dist(at) <= reach
                        && g.work_center(h.id, at) == Some(at)
                        && let Some(e) = g.expected_at(v.player, h.btype, h.pos, (dx, dy)).filter(|e| e.left >= few)
                        && best.is_none_or(|x| e.percent() > x.0)
                    {
                        best = Some((e.percent(), at));
                    }
                    dx += step;
                }
                dy += step;
            }
            // (rocks do not come back: with next to nothing left in reach he goes, and his pickaxe to a better place)
            if h.btype == b::STONECUTTER && best.map_or(0, |x| x.0).max(now.percent()) < 15 {
                orders.push(Command::Demolish { id: h.id });
                continue;
            }
            match best {
                Some((percent, at)) if percent > now.percent() + 5 => orders.push(Command::SetWorkArea { id: h.id, at }),
                None if now.left == 0 => {
                    board.say(News::UsedUp(h.btype), g.tick + 60 * SECOND);
                    // (trees and fish come back)
                    if h.btype == b::STONECUTTER {
                        orders.push(Command::Demolish { id: h.id });
                    }
                }
                _ => {}
            }
        }
    }

}

/// So many percent of the ground around are good for trees, those that stand there already counted.
pub fn fertile(g: &Game, middle: Pos, radius: i32) -> i32 {
    let w = &g.world;
    let around = wusel_game::grid::Spiral::get().up_to(radius as usize);
    let good = |p: Pos| {
        w.inside(p) && {
            let i = w.idx(p);
            tree(g, p) || wusel_game::world::ground::grass_family(w.ground[i]) && !w.blocked(p)
        }
    };
    around.iter().filter(|e| good(middle.offset(e.dx.into(), e.dy.into()))).count() as i32 * 100 / around.len() as i32
}

/// A tree or a young one stands there.
fn tree(g: &Game, p: Pos) -> bool {
    let w = &g.world;
    w.inside(p) && (g.stands_at(w.idx(p)) >> 4 == 7 || (1..=22).contains(&w.deco[w.idx(p)]))
}
