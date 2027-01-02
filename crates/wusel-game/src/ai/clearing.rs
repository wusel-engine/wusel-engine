// SPDX-License-Identifier: GPL-3.0-or-later

//! Room to build on. The town of a sturdy computer player ([`PlayerAi::sturdy`]) stands among trees, and
//! few of its woodcutters stand in it. So a few of them do nothing but make room there: nobody plants
//! trees for them, they are pulled down where none are left, and the next one stands where the wood
//! nearest to the middle of the town is.

use super::desk::Desk;
use super::eco::{Ctrl, EcoAi, Entry, b};
use super::{PlayerAi, sq_center, sq_of};
use super::steer::begins;
use crate::entity::Id;
use crate::game::{Command, Game};
use crate::grid::Pos;

/// So many others there are before one only makes room.
const OTHERS: usize = 2;
/// So far from its middle the town grows.
const TOWN: i32 = 80;
/// So many trees in a square of the map are a wood, and so much of it has to be its own land.
const WOOD: u16 = 20;
const OWN: u16 = 128;
/// Another woodcutter so near to it clears it already.
const BESIDE: i32 = 24;

impl EcoAi {
    fn middle(pa: &PlayerAi) -> Pos {
        Self::mean_pos(pa, b::SAWMILL).unwrap_or(pa.base)
    }

    fn clearers(g: &Game, pa: &PlayerAi) -> usize {
        pa.skill_if_sturdy(g).clearers.max(0) as usize
    }

    /// A woodcutter goes to the nearest square around him that has enough trees: what he walks costs more
    /// time than felling them, and everybody in the thickest wood is in the way of the others. True if his
    /// place was moved.
    pub(super) fn closest_wood(&self, g: &mut Desk, player: u8, c: &Ctrl, now: Pos, enough: u32) -> bool {
        let eco = g.entity_eco(c.id);
        let (x, y) = sq_of(c.pos);
        let around = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy)));
        let woods = around.map(|(x, y)| (Self::content(g, c.btype, x, y, eco), sq_center(x, y))).filter(|w| w.0 > 0);
        let best = woods.max_by_key(|(n, at)| (*n.min(&enough), std::cmp::Reverse(at.dist(c.pos)), *n, at.y, at.x));
        let Some((_, at)) = best.filter(|w| sq_of(w.1) != sq_of(now)) else { return false };
        g.ai_cmd(player, Command::SetWorkArea { id: c.id, at });
        true
    }

    /// A woodcutter who has worked his way into the forest has nothing left around him, and nobody plants
    /// there: his house goes, and the next one is built where trees are. (Not one of the last few.)
    pub(super) fn felled_all(g: &Game, pa: &PlayerAi, c: &Ctrl) -> bool {
        let (eco, (x, y)) = (g.entity_eco(c.id), sq_of(c.pos));
        let mut around = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy)));
        pa.census.built(b::WOODCUTTER) > OTHERS && around.all(|(x, y)| Self::content(g, c.btype, x, y, eco) == 0)
    }

    /// This woodcutter is one of those who only make room: they are the nearest to the middle.
    pub(super) fn only_clears(g: &Game, pa: &PlayerAi, it: (Pos, Id)) -> bool {
        let most = Self::clearers(g, pa);
        if most == 0 || pa.census.count(b::WOODCUTTER) <= most + OTHERS {
            return false;
        }
        let middle = Self::middle(pa);
        let from_middle = |x: (Pos, Id)| (x.0.dist(middle), x.1);
        pa.census.buildings.iter().filter(|x| x.btype == b::WOODCUTTER && from_middle((x.pos, x.id)) < from_middle(it)).count() < most
    }

    /// Where the next one belongs that makes room.
    pub(super) fn next_clearing(&self, g: &Game, player: u8, pa: &PlayerAi) -> Option<Pos> {
        let most = Self::clearers(g, pa);
        let no_place = || self.no_place.iter().any(|x| x.0 == b::WOODCUTTER);
        if most == 0 || begins(pa) || self.alert != 0 || pa.census.count(b::WOODCUTTER) < OTHERS || self.looked_for(b::WOODCUTTER) || no_place() {
            return None;
        }
        let middle = Self::middle(pa);
        let planned = self.entries.iter().filter_map(|(_, e)| match e {
            Entry::Site(s) if s.state <= 2 && s.btype == b::WOODCUTTER => Some(s.pos),
            _ => None,
        });
        let cutters: Vec<Pos> = pa.census.buildings.iter().filter(|x| x.btype == b::WOODCUTTER).map(|x| x.pos).chain(planned).collect();
        if cutters.iter().filter(|c| c.dist(middle) <= TOWN).count() >= most {
            return None;
        }
        let res = &g.ai.res;
        let woods = res.owned(player).iter().filter(|q| res.get(q.0, q.1).is_some_and(|s| s.res[7] >= WOOD && s.owned_by(player) >= OWN)).map(|q| sq_center(q.0, q.1));
        let free = woods.filter(|at| at.dist(middle) <= TOWN && cutters.iter().all(|c| c.dist(*at) > BESIDE));
        free.min_by_key(|at| (at.dist(middle), at.y, at.x))
    }
}
