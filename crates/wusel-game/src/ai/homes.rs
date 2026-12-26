//! Houses for people. A house brings its people once; from then on it only gives a bed to
//! carriers, and nobody else needs one. So a sturdy computer player ([`PlayerAi::sturdy`]) does not
//! collect empty houses: it pulls one down and builds the next one on the same ground, which costs
//! half of a new one and no more land, and whatever is left over goes.

use super::desk::Desk;
use super::eco::{EcoAi, Entry, Goal, HOMES, SiteEv, b};
use super::{Bld, PlayerAi, info};
use crate::entity::Id;
use crate::game::{Command, Game};
use crate::grid::Pos;
use crate::ids::settler::CARRIER;

/// Beds that always stay free.
const FREE_BEDS: i64 = 15;
/// So many empty houses stay for the next time people are short.
const KEPT: usize = 1;
/// So often it looks whether the old house is gone.
const TURNS: u8 = 60;

impl EcoAi {
    /// What a sturdy one does about its people: as long as it is short of them there are houses
    /// going up, several at a time if nobody at all is left to carry anything.
    pub(super) fn homes(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi, pending: &mut Option<u32>) {
        if !Self::wants_people(g, player, pa) {
            return self.clear_home(g, player, pa);
        }
        let most = if Self::all_busy(g, player, pa) { pa.skill().homes.max(1) as usize } else { 1 };
        if self.homes_underway(pa) >= most || self.renew_home(g, player, pa) {
            return;
        }
        let c = &pa.census;
        let big = c.count(b::SAWMILL) >= 2 && c.count(b::STONECUTTER) + c.count(b::STONEMINE) >= 2 || c.count(b::RES_MEDIUM) > 2 || c.count(b::RES_BIG) > 0;
        // (where there is no room for a big one a small one may still stand)
        let fits = |t: &u16| (big || *t != b::RES_BIG) && !self.no_place.iter().any(|n| n.0 == *t);
        let Some(btype) = HOMES.into_iter().rev().find(fits) else { return };
        let at = Self::mean_pos(pa, b::SAWMILL).or_else(|| Self::mean_pos(pa, b::SMALLTOWER)).unwrap_or(pa.base);
        *pending = Some(self.request(Goal::Near { btype, at }));
    }

    fn beds_of(g: &Game, player: u8, btype: u16) -> i64 {
        info(g, g.tribe_of(player), btype).map_or(0, |i| g.residents(player, &i)).into()
    }

    /// Houses that are planned or being built.
    pub(super) fn homes_underway(&self, pa: &PlayerAi) -> usize {
        HOMES.iter().map(|t| self.count_all(pa, *t) - pa.census.built(*t)).sum()
    }

    /// Finished houses out of which everybody has come, and without which there are still enough
    /// beds: the biggest first.
    fn empty_homes(g: &Game, player: u8, pa: &PlayerAi) -> Vec<(Id, u16, Pos)> {
        let free = i64::from(g.players[usize::from(player) - 1].beds) - i64::from(pa.census.settlers(CARRIER)) - FREE_BEDS;
        let empty = |x: &&Bld| x.built && HOMES.contains(&x.btype) && g.entities.building(x.id).is_some_and(|h| h.to_release == 0 && h.site.is_none());
        let mut all: Vec<_> = pa.census.buildings.iter().filter(empty).filter(|x| Self::beds_of(g, player, x.btype) <= free).map(|x| (x.id, x.btype, x.pos)).collect();
        all.sort_unstable_by_key(|x| (std::cmp::Reverse(x.1), x.0));
        all
    }

    /// An empty house makes room for a new one of its kind on the same ground. False: there is
    /// none.
    fn renew_home(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) -> bool {
        let Some(&(id, btype, pos)) = Self::empty_homes(g, player, pa).first() else { return false };
        g.ai_cmd(player, Command::Demolish { id });
        self.site_at(btype, pos);
        true
    }

    /// One house less if there are more empty ones than it will need, the smallest first.
    fn clear_home(&self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        let empty = Self::empty_homes(g, player, pa);
        if empty.len() > KEPT
            && let Some(x) = empty.last()
        {
            g.ai_cmd(player, Command::Demolish { id: x.0 });
        }
    }

    fn site_at(&mut self, btype: u16, pos: Pos) {
        let key = self.next_key;
        self.add(Entry::Site(SiteEv { btype, pos, state: 1, wait: TURNS, id: 0, uid: 0, key }));
    }
}
