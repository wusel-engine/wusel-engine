// SPDX-License-Identifier: GPL-3.0-or-later

//! What the script of a match does here (`wusel_match::script`), and what it forbids. Players
//! count from 0, as everywhere in these rules.

use crate::arena::{BuildingId, MovableId};
use crate::building::{barrack, tower};
use crate::command::Command;
use crate::geo::{Circle, Pos, rings};
use crate::kinds::{BuildingKind, Good, MovableKind, People, Priority};
use crate::notify::Notice;
use crate::player::Player;
use crate::state::{State, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What a player must not build and train. It is said beforehand, so menus can show it and
/// computer players keep to it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Forbidden {
    pub houses: BTreeSet<BuildingKind>,
    pub people: BTreeSet<MovableKind>,
}

impl Player {
    pub fn may_build(&self, kind: BuildingKind) -> bool {
        !self.forbidden.houses.contains(&kind)
    }

    pub fn may_have(&self, kind: MovableKind) -> bool {
        !self.forbidden.people.contains(&kind)
    }

    /// Whether somebody of the player's may carry this weapon. (If not, the smith makes none by
    /// himself: it would only cost iron.)
    pub(crate) fn weapon_is_of_use(&self, weapon: Good) -> bool {
        use crate::kinds::Arm::*;
        let mut arms = [Swordsman, Pikeman, Bowman].into_iter().filter(|&arm| self.people.weapon(arm) == weapon);
        arms.any(|arm| self.may_have(self.people.soldier(arm, 0)))
    }
}

impl State {
    /// `on`: from now on the player may have none of these; otherwise they may again. What is
    /// there stays, also building sites.
    pub fn forbid(&mut self, player: u8, houses: &[BuildingKind], people: &[MovableKind], on: bool) {
        let Some(p) = self.players.get_mut(usize::from(player)) else { return };
        for &kind in houses {
            if on { p.forbidden.houses.insert(kind) } else { p.forbidden.houses.remove(&kind) };
        }
        for &kind in people {
            if on { p.forbidden.people.insert(kind) } else { p.forbidden.people.remove(&kind) };
        }
        if !on {
            // (weapons may be waiting)
            self.with(|w| barrack::call_missing(w, player));
        }
    }

    /// As many people, machines or ships as there is room for around a place.
    pub fn script_people(&mut self, player: u8, kind: MovableKind, count: usize, at: Pos) -> Vec<MovableId> {
        if usize::from(player) >= self.players.len() {
            return Vec::new();
        }
        self.with(|w| {
            let all = crate::gift::appear(w, player, std::iter::repeat_n(kind, count), at);
            for &id in &all {
                w.made(id);
            }
            all
        })
        .unwrap_or_default()
    }

    /// Makes room for a building at `at` or up to `ring` tiles away; towers may stand on land
    /// that belongs to nobody. One swordsman is in a finished tower.
    pub fn script_building(&mut self, player: u8, kind: BuildingKind, at: Pos, ring: i32, finished: bool) -> Option<BuildingId> {
        self.with(|w| {
            let place = rings(at, 0, ring).find(|&p| w.read().script_may_build(player, kind, p))?;
            let id = w.add_building(player, kind, place, finished)?;
            w.notify(Notice::BuildingPlaced { player, building: id, at: place });
            if finished {
                if kind.is_military() {
                    tower::station(w, id, MovableKind::Swordsman1);
                }
                let at = w.s.buildings.get(id).map_or(place, |b| b.door());
                w.notify(Notice::BuildingFinished { player, building: id, at });
            }
            Some(id)
        })?
    }

    /// Another soldier in a tower; `None` if there is no place for this kind.
    pub fn script_man(&mut self, building: BuildingId, kind: MovableKind) -> Option<MovableId> {
        self.with(|w| {
            let id = tower::station(w, building, kind)?;
            w.made(id);
            Some(id)
        })?
    }

    /// A tower with everybody inside belongs to `heir` now, and the land around it.
    pub fn script_give_tower(&mut self, building: BuildingId, heir: u8) -> bool {
        let is_there = |b: &crate::building::Building| b.kind.is_military() && b.is_finished() && b.player != heir;
        let fits = usize::from(heir) < self.players.len() && self.buildings.get(building).is_some_and(is_there);
        fits && self.with(|w| tower::pass_on(w, building, heir)).is_some()
    }

    pub fn script_remove_building(&mut self, building: BuildingId) {
        self.with(|w| w.destroy_building(building, None));
    }

    pub fn script_remove_unit(&mut self, unit: MovableId) {
        self.with(|w| w.vanish(unit));
    }

    /// A building stands still, or works as usual again.
    pub fn script_stop(&mut self, building: BuildingId, on: bool) {
        self.with(|w| w.set_building_priority(building, if on { Priority::Stopped } else { Priority::Low }));
    }

    /// Somebody has so much health, in percent of all there can be. Without any they die, killed
    /// by nobody.
    pub fn script_health(&mut self, unit: MovableId, percent: u8) {
        self.with(|w| {
            let Some((player, kind)) = w.s.movables.get(unit).map(|m| (m.player, m.kind)) else { return };
            let full = i64::from(w.s.full_health(player, kind));
            if percent == 0 {
                w.kill(unit);
            } else if let Some(m) = w.s.movables.get_mut(unit) {
                m.health = ((full * i64::from(percent.min(100)) + 99) / 100) as i32;
            }
        });
    }

    /// Goods for the player; without a place beside the first building. Answers how many found
    /// room.
    pub fn script_give(&mut self, player: u8, good: Good, amount: u32, at: Option<Pos>) -> u32 {
        let Some(start) = self.players.get(usize::from(player)).map(|p| p.start) else { return 0 };
        if !good.is_droppable() {
            return 0;
        }
        let at = at.or_else(|| self.buildings.iter().find(|b| b.player == player).map(|b| b.door())).unwrap_or(start);
        self.with(|w| (0..amount).take_while(|_| w.drop_good_near(at, good).is_some()).count() as u32).unwrap_or(0)
    }

    /// Goods that lie on the player's land for everybody are gone. Answers how many it were.
    pub fn script_take(&mut self, player: u8, good: Good, most: u32) -> u32 {
        self.with(|w| {
            let offers = w.s.economy.offers.iter().map(|(_, o)| o);
            let all: Vec<(Pos, u32)> = offers.filter(|o| o.good == good && w.g.owner(o.at) == Some(player)).map(|o| (o.at, o.amount.into())).collect();
            let places = all.into_iter().flat_map(|(at, amount)| std::iter::repeat_n(at, amount as usize));
            let mut taken = 0;
            for at in places {
                if taken == most {
                    break;
                }
                taken += u32::from(w.take_offered(at, good));
            }
            taken
        })
        .unwrap_or(0)
    }

    /// Peace among all, or war from now on.
    pub fn script_peace(&mut self, on: bool) {
        self.options.agreed.peace = if on { u16::MAX } else { 0 };
        if !on {
            self.with(|w| w.all_look());
        }
    }

    /// Two players and those who are with them are allies, or none. (Whether players may say so
    /// themselves does not matter.) `false`: it is so already.
    pub fn script_allies(&mut self, a: u8, b: u8, on: bool) -> bool {
        let there = |p: u8| usize::from(p) < self.players.len();
        if a == b || !there(a) || !there(b) {
            return false;
        }
        self.with(|w| {
            let changes = w.same_team(a, b) != on;
            if changes {
                w.turn_over(a, b);
                if !on {
                    w.all_look();
                }
            }
            changes
        })
        .unwrap_or(false)
    }

    /// The player sees a circle for so many milliseconds, or for ever.
    pub fn script_reveal(&mut self, player: u8, at: Pos, radius: i32, time: Option<u32>) {
        let until = time.map_or(u32::MAX, |t| self.now.saturating_add(t));
        self.fog.open_eye(player, Some(Circle::new(at, radius)), until);
    }

    /// Units go there and attack whom they meet.
    pub fn script_send(&mut self, player: u8, units: &[MovableId], to: Pos) -> bool {
        self.apply(player, &Command::Move { movables: units.to_vec(), to }).is_ok()
    }

    /// Whether anybody could walk from one place to the other.
    pub fn connects(&self, from: Pos, to: Pos) -> bool {
        self.read().is_some_and(|r| r.g.connected(from, to, false))
    }

    /// Somebody of the usual kind, as the player's people has them.
    pub fn own_kind(&self, player: u8, kind: MovableKind) -> MovableKind {
        self.players.get(usize::from(player)).map_or(People::Roman, |p| p.people).own(kind)
    }
}

impl World<'_> {
    /// Somebody new is there, or has learnt something.
    pub(crate) fn made(&mut self, id: MovableId) {
        if let Some(m) = self.s.movables.get(id) {
            let (player, kind, at) = (m.player, m.kind, m.pos);
            self.notify(Notice::Made { player, movable: id, kind, at });
        }
    }

    /// Those who stand next to each other notice it.
    pub(crate) fn all_look(&mut self) {
        for id in self.s.movables.ids::<MovableId>() {
            self.seen(id, true);
        }
    }
}
