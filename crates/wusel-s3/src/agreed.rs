// SPDX-License-Identifier: GPL-3.0-or-later

//! What people agree on before a match: peace until some minute, mines that never fail, allies on
//! each other's ferries, what becomes of the land of somebody who gives up. Nothing of it is in
//! the original, and all of it is off when a value is zero.
//!
//! **Peace.** Until its minute nobody can hurt, rob or take anything from another team: soldiers,
//! towers and machines of war find no targets, spells against others are refused and cost
//! nothing, thieves find nothing on foreign land, and land of an enemy stays theirs, whatever
//! tower is built beside it and whoever puts up signs there. Everybody may still walk where they
//! like. With the **axis** they may not: a place belongs to the team that began nearest to it,
//! and until the peace ends nobody can be sent to the places of an enemy, or claim them.
//!
//! [`Reader::same_team`] says who is on another side, and computer players plan with it at any
//! time; [`Reader::at_war`] says who may be attacked now.

use crate::arena::{BuildingId, MovableId};
use crate::building::tower;
use crate::geo::Pos;
use crate::goals::MINUTE;
use crate::magic::Spell;
use crate::movable::{Job, units};
use crate::notify::Notice;
use crate::read::Reader;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// See the module. Part of [`crate::state::Options`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agreed {
    /// Nobody can attack before this minute.
    pub peace: u16,
    /// Until then every team stays on its part of the map.
    pub axis: bool,
    /// Mines: 1 find something as long as there is something, 2 never run out, 3 both.
    pub mines: u8,
    /// Fishers do not empty the waters.
    pub endless_fish: bool,
    /// Allies may board each other's ferries.
    pub allied_ferries: bool,
    /// Whose statistics a player sees before the end: 0 all, 1 those of the team, 2 the own ones.
    pub statistics: u8,
    /// What somebody who gives up leaves behind: 0 all of it, 1 ruins and free land, 2 the
    /// soldiers, towers and land to an ally.
    pub given_up: u8,
}

/// Bits of [`Agreed::mines`].
pub(crate) const SURELY: u8 = 1;
pub(crate) const ENDLESS: u8 = 2;

impl Reader<'_> {
    /// How long the peace still lasts, in milliseconds.
    pub fn peace_left(self) -> u32 {
        (u32::from(self.s.options.agreed.peace) * MINUTE).saturating_sub(self.s.now)
    }

    pub fn peace(self) -> bool {
        self.peace_left() > 0
    }

    /// `a` may hurt, rob and take land from `b`.
    pub fn at_war(self, a: u8, b: u8) -> bool {
        !self.same_team(a, b) && !self.peace()
    }

    /// It is no use to set out against anybody yet. Computer players gather their soldiers, and
    /// begin to walk in the last minute, if there is no axis.
    pub fn waits_for_war(self) -> bool {
        self.peace_left() > if self.s.options.agreed.axis { 0 } else { MINUTE }
    }

    /// `p` is an enemy's land, and there is peace.
    pub fn spared(self, player: u8, p: Pos) -> bool {
        self.peace() && self.g.owner(p).is_some_and(|owner| !self.same_team(owner, player))
    }

    /// `p` is nearer to where an enemy began than to any friend, and that counts now. (Not before
    /// the first step: what a map gives to a player is theirs.)
    pub fn beyond_axis(self, player: u8, p: Pos) -> bool {
        if !self.s.options.agreed.axis || !self.peace() || self.s.now == 0 {
            return false;
        }
        let here = (0u8..).zip(&self.s.players).filter(|(_, q)| q.takes_part() && self.g.inside(q.start));
        let nearest = here.min_by_key(|(i, q)| (q.start.distance(p), *i));
        nearest.is_some_and(|(i, _)| !self.same_team(i, player))
    }

    /// `viewer` may look at the statistics of `other` now ([`Agreed::statistics`]).
    pub fn shows_statistics(self, viewer: u8, other: u8) -> bool {
        match self.s.options.agreed.statistics {
            _ if self.is_over() => true,
            1 => self.same_team(viewer, other),
            2 => viewer == other,
            _ => true,
        }
    }

    /// `player` may put people on a ferry of `owner`.
    pub fn may_board(self, player: u8, owner: u8) -> bool {
        player == owner || self.s.options.agreed.allied_ferries && self.same_team(player, owner)
    }

    /// There is peace, and the spell would break it.
    pub fn breaks_peace(self, player: u8, spell: Spell, at: Pos) -> bool {
        use Spell::*;
        match spell {
            Defeatism | FreezeFoes | SendFoes | CurseBowman | Defect | CurseMountain => self.peace(),
            Fear | Pacify | PunishBowmen | Lightning | WrathOfThor => self.peace(),
            RemoveGold | Gilding | ConvertFood | MeltStone | Gifts | SendGoods => self.spared(player, at),
            Irrigate | Desertification | DrainMoor | MeltSnow => self.spared(player, at),
            BurnForest | SummonStone | SummonForest => self.spared(player, at),
            _ => false,
        }
    }

    /// The ally who began nearest to `player` and still plays.
    fn heir(self, player: u8) -> Option<u8> {
        let home = self.s.players.get(usize::from(player))?.start;
        let friends = (0u8..).zip(&self.s.players).filter(|&(i, q)| i != player && q.playing && !q.lost && self.same_team(i, player));
        friends.min_by_key(|(i, q)| (q.start.distance(home), *i)).map(|(i, _)| i)
    }
}

impl World<'_> {
    /// Everybody hears of the last minute of the peace, and of its end. Those who stand next to
    /// each other then notice each other.
    pub(crate) fn peace_turn(&mut self) {
        let end = u32::from(self.s.options.agreed.peace) * MINUTE;
        if end == 0 {
            return;
        }
        if self.s.now + MINUTE == end {
            self.notify(Notice::PeaceEnds);
        }
        if self.s.now == end {
            self.notify(Notice::PeaceOver);
            for id in self.s.movables.ids::<MovableId>() {
                self.seen(id, true);
            }
        }
    }

    /// The player gives up: they have lost, and the others play on. What they had stays where it
    /// is, falls down or goes to an ally ([`Agreed::given_up`]).
    pub(crate) fn give_up(&mut self, player: u8) {
        self.s.players[usize::from(player)].lost = true;
        self.notify(Notice::GaveUp { player });
        match self.s.options.agreed.given_up {
            1 => self.leave_ruins(player, None),
            2 => {
                let heir = self.read().heir(player);
                self.leave_ruins(player, heir);
            }
            _ => {}
        }
    }

    /// Everything of `player` is gone; soldiers, towers and the land go to `heir`, if there is one.
    fn leave_ruins(&mut self, player: u8, heir: Option<u8>) {
        if let Some(heir) = heir {
            self.hand_over(player, heir);
        }
        for id in self.s.buildings.ids::<BuildingId>() {
            if self.s.buildings.get(id).is_some_and(|b| b.player == player) {
                self.destroy_building(id, None);
            }
        }
        for id in self.s.movables.ids::<MovableId>() {
            if self.s.movables.get(id).is_some_and(|m| m.player == player) {
                self.kill(id);
            }
        }
        self.leave_land(player, heir);
    }

    fn hand_over(&mut self, player: u8, heir: u8) {
        for id in self.s.movables.ids::<MovableId>() {
            let Some(m) = self.s.movables.get(id).filter(|m| m.player == player) else { continue };
            // (specialists who were carriers need a bed, and theirs are gone)
            if m.visible && matches!(m.job, Job::Unit(_)) && (units::is_person(m) || m.kind.is_machine()) && !m.kind.is_specialist() {
                self.displace(id, heir, m.pos);
            }
        }
        for id in self.s.buildings.ids::<BuildingId>() {
            if self.s.buildings.get(id).is_some_and(|b| b.player == player) {
                tower::pass_on(self, id, heir);
            }
        }
    }
}
