// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Military buildings: who lives in them, coins and armour, and how they change hands.
//!
//! What they share with headquarters and harbours under attack is in
//! [`siege`](super::siege), the soldiers themselves are in
//! [`figures::soldier`](crate::figures::soldier) and the files next to it.

use super::What;
use crate::State;
use crate::arena::ObjId;
use crate::commands::{Command, Refused};
use crate::data::{BuildingType, Good, MILITARY_SCALE, RANKS, SOLDIERS};
use crate::event::Timer;
use crate::first;
use crate::figures::soldier::{Act, Attack, Task};
use crate::geometry::{Dir, Pt};
use crate::notes::{Message, Note};
use crate::path::Finder;
use crate::queries::Wanted;
use crate::settings::{DefenderSetting, DemolitionBan, OnCapture, Pace, SeaAttack};
use crate::territory::Reason;
use serde::{Deserialize, Serialize};

/// Attackers this near to a building that was just taken help to fill it.
const HELP_FILLING_WAY: u32 = 15;
/// A harbour place this near can be the goal of an attack by sea.
const SEA_ATTACK_DISTANCE: u32 = 15;

// Events; 0 is the queue at the door.
const ORDER_COIN: u32 = 1;
const PROMOTE: u32 = 2;
const ORDER_ARMOR: u32 = 3;
const PUT_ON_ARMOR: u32 = 4;

const ORDER_WAIT: u32 = 200;
const ORDER_WAIT_MORE: u32 = 400;
const NEXT_WAIT: u32 = 30;
const NEXT_WAIT_MORE: u32 = 10;

/// In the original game this much of the distance beyond the reach takes everybody away.
const FADES: u32 = 42;

/// How many of [`FADES`] attackers come from so far.
pub(crate) fn share_that_comes(distance: u32, reach: u32) -> u32 {
    // Beyond this nobody comes, however many there are.
    const STAY: u32 = 13;
    let share = (reach + FADES).saturating_sub(distance).min(FADES);
    if share < STAY { 0 } else { share }
}

/// How near an enemy at this distance is in the original game.
fn zone(distance: u32) -> Border {
    match distance {
        0..18 => Border::Near,
        18..24 => Border::Mid,
        _ => Border::Far,
    }
}

/// How near the enemy is. The nearer, the more soldiers move in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum Border {
    #[default]
    Far,
    Mid,
    /// Not near an enemy, but at a sea with harbours of others.
    Harbor,
    Near,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Military {
    pub never_occupied: bool,
    pub border: Border,
    /// Soldiers inside, the weakest first.
    pub troops: Vec<ObjId>,
    /// Soldiers on their way.
    pub ordered: Vec<ObjId>,
    /// At most so many of each rank.
    pub limits: [u32; RANKS],
    pub coins: u32,
    pub coins_allowed: bool,
    pub armor: u32,
    pub armor_allowed: bool,
    pub(crate) ordered_coins: Vec<ObjId>,
    pub(crate) ordered_armor: Vec<ObjId>,
    /// An enemy is on his way in and nobody stops him. Nobody else attacks it then.
    pub capturing: bool,
    /// Enemies on their way in.
    pub(crate) capturers: u32,
    /// Attackers from farther away who will move in too.
    pub(crate) far_capturers: Vec<ObjId>,
    regulating: bool,
    coin_timer: Option<Timer>,
    armor_timer: Option<Timer>,
    promotion: Option<Timer>,
    armoring: Option<Timer>,
}

impl Default for Military {
    fn default() -> Self {
        Self {
            never_occupied: true,
            border: Border::Far,
            troops: Vec::new(),
            ordered: Vec::new(),
            limits: [0; RANKS],
            coins: 0,
            coins_allowed: true,
            armor: 0,
            armor_allowed: true,
            ordered_coins: Vec::new(),
            ordered_armor: Vec::new(),
            capturing: false,
            capturers: 0,
            far_capturers: Vec::new(),
            regulating: false,
            coin_timer: None,
            armor_timer: None,
            promotion: None,
            armoring: None,
        }
    }
}

impl Military {
    pub fn is_near_border(&self) -> bool {
        self.border == Border::Near
    }
}

impl State {
    #[track_caller]
    pub fn military(&self, id: ObjId) -> &Military {
        match &self.building(id).what {
            What::Military(military) => military,
            _ => panic!("{id:?} is not a military building"),
        }
    }

    #[track_caller]
    pub(crate) fn military_mut(&mut self, id: ObjId) -> &mut Military {
        match &mut self.building_mut(id).what {
            What::Military(military) => military,
            _ => panic!("{id:?} is not a military building"),
        }
    }

    pub(crate) fn is_military(&self, id: ObjId) -> bool {
        self.building(id).typ.is_military()
    }

    /// Soldiers that fit in.
    pub fn max_troops(&self, id: ObjId) -> u32 {
        self.house(id).troops
    }

    /// Coins that fit in; the same number of armours does.
    pub fn max_coins(&self, id: ObjId) -> u32 {
        self.house(id).coins
    }

    pub(super) fn military_built(&mut self, id: ObjId) {
        // Known at once, so that enemies nearby notice it.
        self.world.add_military(self.pos(id), id);
        let max = self.max_troops(id);
        let options = &self.settings.options;
        let (coins, armor) = (!options.no_coins_at_first, !options.no_armor_at_first);
        let military = self.military_mut(id);
        military.limits = [max; RANKS];
        military.coins_allowed = coins;
        military.armor_allowed = armor;
        // Open until somebody comes.
        self.open_door(id);
    }

    pub(super) fn end_military(&mut self, id: ObjId) {
        let (pos, player) = (self.pos(id), self.node(id).player);
        self.world.remove_military(pos, id);
        self.cancel_orders(id);
        for soldier in std::mem::take(&mut self.military_mut(id).troops) {
            self.soldier_mut(soldier).home = None;
            self.world.add_figure(pos, soldier);
            self.start_wandering(soldier, None);
            let dir = Dir::from_index(self.rng.rand(6));
            self.start_walking(soldier, dir);
        }
        for attacker in std::mem::take(&mut self.military_mut(id).far_capturers) {
            self.attacker_lost_goal(attacker);
        }
        let military = self.military_mut(id);
        let (coins, armor) = (military.coins, military.armor);
        let timers = [
            military.coin_timer.take(),
            military.armor_timer.take(),
            military.promotion.take(),
            military.armoring.take(),
        ];
        for mut timer in timers {
            self.events.remove(&mut timer);
        }
        self.player_mut(player).change_goods(Good::Coins, -(coins as i32));
        self.player_mut(player).change_goods(Good::Armor, -(armor as i32));
        self.end_garrison(id);
        if !self.military(id).never_occupied {
            self.recalc_territory(id, Reason::Destroyed);
        }
    }

    pub(super) fn military_event(&mut self, id: ObjId, event: u32) {
        match event {
            super::garrison::LEAVE => {
                self.building_mut(id).garrison.timer = None;
                self.first_leaves(id);
                if self.building(id).garrison.leaving.is_empty() {
                    self.building_mut(id).garrison.going_out = false;
                } else {
                    let wait = NEXT_WAIT + self.rng.rand(NEXT_WAIT_MORE);
                    self.building_mut(id).garrison.timer =
                        Some(self.events.add(id, wait, super::garrison::LEAVE));
                }
                self.regulate_troops(id);
            }
            ORDER_COIN => {
                self.military_mut(id).coin_timer = None;
                self.search_coins(id);
            }
            PROMOTE => {
                self.military_mut(id).promotion = None;
                self.promote_troops(id);
            }
            ORDER_ARMOR => {
                self.military_mut(id).armor_timer = None;
                self.search_armor(id);
            }
            PUT_ON_ARMOR => {
                self.military_mut(id).armoring = None;
                self.armor_strongest(id);
            }
            _ => {}
        }
    }

    // Soldiers

    /// The order in a building: by rank, then those with armour, then the older ones.
    fn soldier_order(&self, id: ObjId) -> (usize, bool, ObjId) {
        (self.soldier_rank(id), self.fig(id).armored, id)
    }

    /// Where somebody belongs in a sorted list. Putting on armour leaves a soldier where he
    /// is, so the list may be slightly out of order; then it matters how one searches.
    fn soldier_place(&self, list: &[ObjId], soldier: ObjId) -> usize {
        let order = self.soldier_order(soldier);
        let (mut first, mut count) = (0, list.len());
        while count > 0 {
            let half = count / 2;
            if self.soldier_order(list[first + half]) < order {
                first += half + 1;
                count -= half + 1;
            } else {
                count = half;
            }
        }
        first
    }

    fn insert_in_troops(&mut self, id: ObjId, soldier: ObjId) {
        let place = self.soldier_place(&self.military(id).troops, soldier);
        self.military_mut(id).troops.insert(place, soldier);
    }

    pub(super) fn military_gets_worker(&mut self, id: ObjId, soldier: ObjId) {
        let place = self.soldier_place(&self.military(id).ordered, soldier);
        self.military_mut(id).ordered.insert(place, soldier);
    }

    /// Everybody who belongs to the building or soon will.
    pub(crate) fn all_soldiers(&self, id: ObjId) -> impl Iterator<Item = ObjId> + '_ {
        let (military, garrison) = (self.military(id), &self.building(id).garrison);
        let lists = [&military.troops, &military.ordered, &garrison.on_mission, &military.far_capturers];
        lists.into_iter().flatten().copied().chain(garrison.defender)
    }

    /// How many soldiers shall be here, by the player's settings.
    pub fn required_troops(&self, id: ObjId) -> u32 {
        if let Some([most, _]) = self.garrison(id) {
            return most.min(self.max_troops(id));
        }
        let i = 4 + self.military(id).border as usize;
        let setting = u32::from(self.player(self.node(id).player).military_settings[i]);
        (self.max_troops(id) - 1) * setting / u32::from(MILITARY_SCALE[i]) + 1
    }

    /// Is there a warehouse where this rank can go? `known` remembers the answers.
    fn can_go_home(&mut self, id: ObjId, rank: usize, known: &mut [Option<bool>; RANKS]) -> bool {
        if let Some(answer) = known[rank] {
            return answer;
        }
        let (player, job) = (self.node(id).player, SOLDIERS[rank]);
        let fits = |s: &Self, w: ObjId| !s.warehouse(w).job_orders(job).stop;
        let answer = self.find_warehouse(player, id, fits, true, false, None).is_some();
        known[rank] = Some(answer);
        answer
    }

    /// Takes up to `count` ordered soldiers off the list, in the order of `candidates`, and
    /// sends them home. Answers how many are still too many.
    fn cancel_ordered(
        &mut self,
        id: ObjId,
        candidates: Vec<ObjId>,
        mut count: u32,
        known: &mut [Option<bool>; RANKS],
    ) -> u32 {
        let mut leaving = Vec::new();
        for soldier in candidates {
            if count == 0 {
                break;
            }
            if self.can_go_home(id, self.soldier_rank(soldier), known) {
                self.military_mut(id).ordered.retain(|&s| s != soldier);
                leaving.push(soldier);
                count -= 1;
            }
        }
        for soldier in leaving {
            self.soldier_not_needed(soldier);
        }
        count
    }

    /// The same for soldiers inside; one always stays.
    fn send_home(
        &mut self,
        id: ObjId,
        candidates: Vec<ObjId>,
        mut count: u32,
        known: &mut [Option<bool>; RANKS],
    ) -> u32 {
        for soldier in candidates {
            if count == 0 || self.military(id).troops.len() <= 1 {
                break;
            }
            if self.can_go_home(id, self.soldier_rank(soldier), known) {
                self.soldier_leaves_for_good(soldier, id);
                self.leave_building(id, soldier);
                self.military_mut(id).troops.retain(|&s| s != soldier);
                count -= 1;
            }
        }
        count
    }

    /// Orders soldiers or sends some home, so that the number is right.
    pub(crate) fn regulate_troops(&mut self, id: ObjId) {
        if self.military(id).capturing || self.military(id).regulating || self.is_guest(self.node(id).player) {
            return;
        }
        self.military_mut(id).regulating = true;
        let player = self.node(id).player;
        let mut known = [None; RANKS];
        let mut counts = [0; RANKS];
        for soldier in self.all_soldiers(id) {
            counts[self.soldier_rank(soldier)] += 1;
        }
        let limits = self.military(id).limits;
        let mut lack = [0; RANKS];
        for rank in 0..RANKS {
            if counts[rank] <= limits[rank] {
                lack[rank] = limits[rank] - counts[rank];
                continue;
            }
            let mut excess = counts[rank] - limits[rank];
            let of_rank = |s: &Self, list: &[ObjId]| -> Vec<ObjId> {
                list.iter().copied().filter(|&x| s.soldier_rank(x) == rank).collect()
            };
            let ordered = of_rank(self, &self.military(id).ordered);
            excess = self.cancel_ordered(id, ordered, excess, &mut known);
            let inside = of_rank(self, &self.military(id).troops);
            self.send_home(id, inside, excess, &mut known);
        }

        let (required, there) = (self.required_troops(id), self.all_soldiers(id).count() as u32);
        if there > required {
            let weak_first = self.player(player).military_settings[1] >= MILITARY_SCALE[1] / 2;
            let in_order = |list: &[ObjId]| -> Vec<ObjId> {
                if weak_first { list.to_vec() } else { list.iter().rev().copied().collect() }
            };
            let ordered = in_order(&self.military(id).ordered);
            let excess = self.cancel_ordered(id, ordered, there - required, &mut known);
            let inside = in_order(&self.military(id).troops);
            self.send_home(id, inside, excess, &mut known);
        } else if required > there {
            let mut count = required - there;
            if !self.building(id).garrison.attackers.is_empty()
                && self.settings.options.defenders == DefenderSetting::LimitsReoccupation
            {
                let setting = u32::from(self.player(player).military_settings[2]);
                count = setting * count / u32::from(MILITARY_SCALE[2]);
            }
            if self.is_connected(id) {
                self.order_troops(id, lack, count);
            }
        }
        self.military_mut(id).regulating = false;
    }

    /// Nothing and nobody comes any more.
    fn cancel_orders(&mut self, id: ObjId) {
        for soldier in std::mem::take(&mut self.military_mut(id).ordered) {
            self.soldier_not_needed(soldier);
        }
        for ware in std::mem::take(&mut self.military_mut(id).ordered_coins) {
            self.ware_not_needed(ware);
        }
        for ware in std::mem::take(&mut self.military_mut(id).ordered_armor) {
            self.ware_not_needed(ware);
        }
    }

    /// A soldier has come to stay; he is off the map already.
    pub(crate) fn soldier_moves_in(&mut self, id: ObjId, soldier: ObjId) {
        self.military_mut(id).ordered.retain(|&s| s != soldier);
        self.insert_in_troops(id, soldier);
        if self.military(id).never_occupied {
            let (player, pos, typ) = (self.node(id).player, self.pos(id), self.building(id).typ);
            self.message(player, Message::Occupied(typ), Some(pos));
            self.military_mut(id).never_occupied = false;
            self.building_mut(id).holds_since = self.events.now();
            self.recalc_territory(id, Reason::Built);
            self.close_door(id);
        } else {
            self.prepare_promotion(id, false);
            self.prepare_armoring(id);
        }
        self.search_coins(id);
        self.search_armor(id);
    }

    /// A soldier of this building is back from outside, or an attacker has come in. He is
    /// off the map already and lives on as somebody who rests inside.
    pub(super) fn military_soldier_returns(&mut self, id: ObjId, soldier: ObjId) {
        let resting = self.soldier_rests(soldier);
        self.soldier_moves_in(id, resting);
        self.soldier_mut(soldier).home = None;
        self.events.kill.push_back(soldier);
        let garrison = &mut self.building_mut(id).garrison;
        if garrison.defender == Some(soldier) {
            garrison.defender = None;
        } else if garrison.on_mission.contains(&soldier) {
            garrison.on_mission.retain(|&s| s != soldier);
        } else if self.military(id).capturing || self.military(id).far_capturers.contains(&soldier) {
            return;
        }
        self.regulate_troops(id);
    }

    /// An ordered soldier turns back.
    pub(crate) fn soldier_does_not_come(&mut self, id: ObjId, soldier: ObjId) {
        self.military_mut(id).ordered.retain(|&s| s != soldier);
        self.regulate_troops(id);
    }

    /// Who goes out and fights: the player's setting chooses among the ranks there are.
    fn choose_soldier(&self, id: ObjId) -> Option<ObjId> {
        let mut candidates: [Option<ObjId>; RANKS] = [None; RANKS];
        for &soldier in &self.military(id).troops {
            candidates[self.soldier_rank(soldier)].get_or_insert(soldier);
        }
        let ranks: Vec<ObjId> = candidates.into_iter().flatten().collect();
        let i = self.strength_index(self.node(id).player, ranks.len())?;
        ranks.get(i).copied()
    }

    /// Which of `ranks` ranks fights, from weak to strong.
    pub(super) fn strength_index(&self, player: u8, ranks: usize) -> Option<usize> {
        let setting = usize::from(self.player(player).military_settings[1]);
        Some(ranks.checked_sub(1)? * setting / usize::from(MILITARY_SCALE[1]))
    }

    /// Takes a soldier out of the building to do something.
    fn troop_on_mission(&mut self, id: ObjId, soldier: ObjId, act: Act, task: Task) -> ObjId {
        self.military_mut(id).troops.retain(|&s| s != soldier);
        self.soldier_goes_out(soldier, act, task)
    }

    pub(super) fn military_provides_defender(&mut self, id: ObjId, attacker: ObjId) -> Option<ObjId> {
        let soldier = self.choose_soldier(id)?;
        Some(self.troop_on_mission(id, soldier, Act::DefenderToFlag, Task::Defend { attacker: Some(attacker) }))
    }

    pub(super) fn military_sends_helper(&mut self, id: ObjId, attacker: ObjId, goal: ObjId) -> Option<ObjId> {
        if self.military(id).troops.len() <= 1 {
            return None;
        }
        let soldier = self.choose_soldier(id)?;
        let task = Task::Help { attacker: Some(attacker), goal: Some(goal) };
        let helper = self.troop_on_mission(id, soldier, Act::ToAttacker, task);
        self.building_mut(goal).garrison.helpers.push(helper);
        self.building_mut(id).garrison.on_mission.push(helper);
        self.leave_building(id, helper);
        Some(helper)
    }

    /// `harbor`: where he goes to cross the sea.
    pub(crate) fn send_attacker(&mut self, id: ObjId, soldier: ObjId, goal: ObjId, harbor: Option<Pt>) {
        let attack = Attack::new(goal, self.players.len(), harbor);
        let act = if harbor.is_some() { Act::ToHarbor } else { Act::ToGoal };
        let attacker = self.troop_on_mission(id, soldier, act, Task::Attack(attack));
        self.building_mut(goal).garrison.attackers.push(attacker);
        self.building_mut(id).garrison.on_mission.push(attacker);
        self.leave_building(id, attacker);
    }

    /// How many soldiers of this building can attack a place.
    pub fn soldiers_for_attack(&self, finder: &mut Finder, id: ObjId, at: Pt) -> u32 {
        let player = self.node(id).player;
        let setting = u32::from(self.player(player).military_settings[3]);
        let troops = self.military(id).troops.len() as u32;
        let count = match self.garrison(id) {
            Some([_, least]) => troops.saturating_sub(least.max(1)),
            None => troops.saturating_sub(1) * setting / u32::from(MILITARY_SCALE[3]),
        };
        let pos = self.pos(id);
        let reach = self.book(player).attack_distance;
        let count = match self.pace(player) {
            _ if self.as_first_original(player) => {
                if self.world.size().distance(pos, at) <= reach { count } else { 0 }
            }
            // One fewer per node beyond the distance.
            Pace::Roots => count.saturating_sub(self.world.size().distance(pos, at).saturating_sub(reach)),
            Pace::Original => count * share_that_comes(self.world.size().straight(pos, at), reach) / FADES,
        };
        let way = |finder: &mut Finder| finder.free.on_foot(self, pos, at, self.book(player).attack_way, false);
        if count > 0 && way(finder).is_some() { count } else { 0 }
    }

    /// So far (nodes) at least four of five soldiers still come: how far away it is worth looking
    /// for somebody to attack, and from where a harbour takes soldiers.
    pub fn attack_range(&self, player: u8) -> u32 {
        let reach = self.book(player).attack_distance;
        match self.pace(player) {
            Pace::Roots => reach,
            Pace::Original => reach + FADES / 5,
        }
    }

    /// How many soldiers a player can send against a building.
    pub fn attackers_for(&self, finder: &mut Finder, player: u8, at: Pt) -> u32 {
        let Some(goal) = self.building_at(at).filter(|&b| self.is_attackable(b, player)) else { return 0 };
        self.attacking_buildings(player, goal).into_iter().map(|b| self.soldiers_for_attack(finder, b, at)).sum()
    }

    /// The same by the distance of their houses, in steps of eight nodes; the last number has all from there on.
    pub fn attackers_by_distance(&self, finder: &mut Finder, player: u8, at: Pt) -> [u32; 4] {
        let mut groups = [0; 4];
        if let Some(goal) = self.building_at(at).filter(|&b| self.is_attackable(b, player)) {
            for house in self.attacking_buildings(player, goal) {
                let distance = self.world.size().distance(self.pos(house), at);
                groups[(distance.saturating_sub(1) / 8).min(3) as usize] += self.soldiers_for_attack(finder, house, at);
            }
        }
        groups
    }

    pub(crate) fn attacking_buildings(&self, player: u8, goal: ObjId) -> Vec<ObjId> {
        let mut near = self.world.military_near(self.pos(goal), 3);
        near.retain(|&b| self.node(b).player == player && self.is_military(b));
        near
    }

    fn attack(&mut self, player: u8, at: Pt, count: u32, strong: bool) -> Result<(), Refused> {
        let goal = self.building_at(at).ok_or(Refused::NothingThere)?;
        if !self.is_attackable(goal, player) {
            return Err(Refused::Forbidden);
        }
        // Soldier, rank and distance, in the order in which they are taken.
        let mut candidates: Vec<(ObjId, usize, u32)> = Vec::new();
        let mut finder = std::mem::take(&mut self.finder);
        let mut houses = self.attacking_buildings(player, goal);
        // There the nearest house sends everybody it can spare, then the next one.
        let by_house = self.as_first_original(player);
        if by_house {
            houses.sort_by_key(|&b| self.world.size().distance(self.pos(b), at));
        }
        for building in houses {
            let available = self.soldiers_for_attack(&mut finder, building, at) as usize;
            let distance = self.world.size().distance(self.pos(building), at);
            let mut troops = self.military(building).troops.clone();
            if strong {
                troops.reverse();
            }
            for soldier in troops.into_iter().take(available) {
                let rank = self.soldier_rank(soldier);
                let after = |&(_, r, d): &(ObjId, usize, u32)| {
                    (if strong { r < rank } else { r > rank }) || (r == rank && d > distance)
                };
                let place = candidates.iter().position(after).filter(|_| !by_house).unwrap_or(candidates.len());
                candidates.insert(place, (soldier, rank, distance));
            }
        }
        self.finder = finder;
        if candidates.is_empty() {
            return Err(Refused::NobodyFree);
        }
        for (soldier, ..) in candidates.into_iter().take(count as usize) {
            if let Some(home) = self.soldier(soldier).home {
                self.send_attacker(home, soldier, goal, None);
            }
        }
        Ok(())
    }

    // The border

    /// Works out `border` anew after enemy buildings nearby have come or gone.
    pub(crate) fn look_for_enemies(&mut self, id: ObjId) {
        self.look_for_enemies_except(id, None);
    }

    /// `except` is being destroyed. (Houses of the first game look round by themselves now and then, all but a new one
    /// can wait for that.)
    pub(crate) fn look_for_enemies_except(&mut self, id: ObjId, except: Option<ObjId>) {
        let (pos, player) = (self.pos(id), self.node(id).player);
        let looks_round = self.as_first_original(player);
        if looks_round && except.is_some() {
            return;
        }
        let territory = |s: &Self, b: ObjId| s.house(b).territory;
        let (radius, attack_distance) = (territory(self, id), self.book(player).attack_distance);
        let reach = |troops: u32| attack_distance + troops - 1;
        let before = std::mem::take(&mut self.military_mut(id).border);
        let first = self.is_first(player);
        let original = self.world_pace() == Pace::Original;
        for other in self.world.military_near(pos, 3) {
            let owner = self.node(other).player;
            if Some(other) == except || owner == player || !self.can_attack(owner, player) {
                continue;
            }
            if looks_round && self.as_first_original(owner) {
                continue;
            }
            let place = self.pos(other);
            let distance = self.world.size().distance(pos, place);
            let mut border = if original && !first {
                zone(self.world.size().straight(pos, place))
            } else if distance <= radius + territory(self, other) {
                Border::Near
            } else if first {
                first::threat(distance)
            } else if distance < reach(self.max_troops(id))
                || (self.is_military(other) && distance < reach(self.max_troops(other)))
            {
                Border::Mid
            } else {
                Border::Far
            };
            if border != Border::Far
                && self.settings.options.border_must_be_reachable
                && !self.land_connects(place, pos, self.book(player).attack_way)
            {
                border = Border::Far;
            }
            let own = &mut self.military_mut(id).border;
            *own = border.max(*own);
            if self.is_military(other) {
                self.enemy_near(other, border);
            }
        }
        if self.military(id).border <= Border::Mid
            && !first
            && self.settings.options.sea_attack != SeaAttack::Off
            && self.world.seas.harbors.iter().any(|h| self.world.size().distance(pos, h.pos) < SEA_ATTACK_DISTANCE + 2)
        {
            self.military_mut(id).border = Border::Harbor;
        }
        if looks_round {
            self.military_mut(id).border = self.nearest_enemy(id);
        }
        self.border_was(id, before);
        self.regulate_troops(id);
    }

    /// How near the enemy is, for a house of the first game that has looked round.
    pub(crate) fn threat_is(&mut self, id: ObjId, border: Border) {
        let before = std::mem::replace(&mut self.military_mut(id).border, border);
        if before != border {
            self.border_was(id, before);
            self.regulate_troops(id);
        }
    }

    /// Somebody has built nearby.
    fn enemy_near(&mut self, id: ObjId, border: Border) {
        if self.as_first_original(self.node(id).player) {
            return;
        }
        let first = self.is_first(self.node(id).player);
        let own = &mut self.military_mut(id).border;
        let before = *own;
        if border == Border::Near || (border == Border::Mid && *own == Border::Far) {
            *own = border;
        }
        if first {
            *own = border.max(before);
        }
        self.border_was(id, before);
        self.regulate_troops(id);
    }

    fn border_was(&mut self, id: ObjId, before: Border) {
        if self.military(id).border != before {
            self.note(Note::BorderChanged { player: self.node(id).player, building: id });
        }
    }

    // Changing hands

    /// The building has a new owner. Whoever fought for the old one is told.
    pub(crate) fn capture(&mut self, id: ObjId, player: u8) {
        let old = self.node(id).player;
        let (pos, typ) = (self.pos(id), self.building(id).typ);
        for (good, count) in
            [(Good::Coins, self.military(id).coins), (Good::Armor, self.military(id).armor)]
        {
            self.player_mut(old).change_goods(good, -(count as i32));
            self.player_mut(player).change_goods(good, count as i32);
        }
        self.military_mut(id).limits = [self.max_troops(id); RANKS];
        for soldier in std::mem::take(&mut self.building_mut(id).garrison.on_mission) {
            self.soldier_lost_home(soldier);
        }
        self.cancel_orders(id);
        for helper in std::mem::take(&mut self.building_mut(id).garrison.helpers) {
            self.helper_lost_goal(helper);
        }
        for attacker in std::mem::take(&mut self.military_mut(id).far_capturers) {
            self.attacker_lost_goal(attacker);
        }

        self.unregister_building(id, old);
        // Whoever was sent home from a storehouse nearby may have been ordered again at once.
        self.cancel_orders(id);
        self.node_mut(id).player = player;
        if self.is_guest(old) && !self.is_guest(player) {
            self.building_of_guest_taken(id);
        }
        self.register_building(id);
        self.capture_flag(self.flag_of(id), player);
        self.recalc_territory(id, Reason::Captured);
        let sight = self.military_sight(self.house(id).territory) + 1;
        self.recalc_visibility_around(pos, sight, old, None);
        self.look_for_enemies(id);
        for other in self.world.military_near(pos, 4) {
            let owner = self.node(other).player;
            if self.can_attack(owner, old) && self.is_military(other) && !self.as_first_original(owner) {
                self.look_for_enemies(other);
            }
        }

        // Whoever is on the way into the building or out of it.
        let road = self.node(id).routes[Dir::SE as usize];
        for p in [pos, self.world.next(pos, Dir::SE)] {
            for figure in self.world.figures(p).to_vec() {
                if self.is_figure(figure) && self.fig(figure).road == road && self.fig(figure).player != player {
                    self.abrogate(figure);
                    self.start_wandering(figure, None);
                }
            }
        }
        self.dismiss_attackers(id, false);
        self.message(old, Message::Lost(typ), Some(pos));
        self.message(player, Message::Captured(typ), Some(pos));
        let options = &self.settings.options;
        let (coins, armor) = (options.coins_on_capture, options.armor_on_capture);
        let military = self.military_mut(id);
        for (allowed, option) in [(&mut military.coins_allowed, coins), (&mut military.armor_allowed, armor)] {
            match option {
                OnCapture::Keep => {}
                OnCapture::Enable => *allowed = true,
                OnCapture::Disable => *allowed = false,
            }
        }
    }

    /// Sends attackers away who must not attack the owner; `moving_in`: but not those who
    /// are about to come in.
    fn dismiss_attackers(&mut self, id: ObjId, moving_in: bool) {
        let player = self.node(id).player;
        for attacker in self.building(id).garrison.attackers.clone() {
            // Somebody told before him may have changed the list.
            if !self.building(id).garrison.attackers.contains(&attacker) {
                continue;
            }
            let owner = self.fig(attacker).player;
            let stays = if moving_in { self.act(attacker) == Act::CapturingNext } else { owner == player };
            if !stays && !self.can_attack(owner, player) {
                self.building_mut(id).garrison.attackers.retain(|&a| a != attacker);
                self.goal_is_full(attacker);
            }
        }
    }

    /// Calls more of the attackers in while there is room.
    pub(crate) fn need_occupying_troops(&mut self, id: ObjId) {
        let (pos, flag, player) = (self.pos(id), self.flag_place(id), self.node(id).player);
        // In the original game they fill it up; whoever is too many goes home as soon as a
        // road leads there.
        let (needed, near, far) = match self.pace(player) {
            Pace::Roots => (self.required_troops(id), 10, HELP_FILLING_WAY),
            Pace::Original => (self.max_troops(id), 5, 6),
        };
        let military = self.military(id);
        let there =
            military.troops.len() as u32 + military.capturers + self.building(id).garrison.on_mission.len() as u32;
        if needed > there {
            let own: Vec<ObjId> =
                self.building(id).garrison.attackers.iter().copied().filter(|&a| self.fig(a).player == player).collect();
            let mut best: Option<(ObjId, u32)> = None;
            for &attacker in &own {
                let radius = self.attack_data(attacker).radius;
                if self.act(attacker) == Act::AroundBuilding
                    && best.is_none_or(|(_, r)| radius < r)
                    && self.way_on_foot(self.pos(attacker), flag, near, false).is_some()
                {
                    best = Some((attacker, radius));
                }
            }
            if let Some((attacker, _)) = best {
                self.attacker_captures(attacker);
                self.military_mut(id).capturers += 1;
                return;
            }
            for attacker in own {
                if needed <= there + self.military(id).far_capturers.len() as u32 {
                    break;
                }
                let comes = matches!(
                    self.act(attacker),
                    Act::ToGoal | Act::MeetEnemy | Act::WaitingForFight | Act::Fighting
                );
                if comes && self.world.size().distance(self.pos(attacker), pos) < far {
                    self.building_mut(id).garrison.attackers.retain(|&a| a != attacker);
                    self.military_mut(id).far_capturers.push(attacker);
                }
            }
        }
        self.dismiss_attackers(id, true);
    }

    pub(crate) fn capture_begins(&mut self, id: ObjId) {
        let military = self.military_mut(id);
        military.capturing = true;
        military.capturers += 1;
    }

    /// Somebody inside can defend it after all.
    pub(crate) fn capture_ends(&mut self, id: ObjId) {
        let military = self.military_mut(id);
        military.capturing = false;
        military.capturers = 0;
    }

    pub(crate) fn capturer_arrived(&mut self, id: ObjId) {
        let military = self.military_mut(id);
        debug_assert!(military.capturers > 0);
        military.capturers = military.capturers.saturating_sub(1);
        if military.capturers == 0 {
            self.need_occupying_troops(id);
            if self.military(id).capturers > 0 {
                return;
            }
            self.military_mut(id).capturing = false;
            self.regulate_troops(id);
        }
    }

    /// `walks_in`: he is at the flag and goes on into the building.
    pub(crate) fn far_capturer_arrived(&mut self, id: ObjId, attacker: ObjId, walks_in: bool) {
        if self.military(id).capturing {
            self.military_mut(id).far_capturers.retain(|&a| a != attacker);
            self.building_mut(id).garrison.attackers.push(attacker);
        } else if walks_in {
            self.call_next_far_capturer(id, attacker);
        }
    }

    fn call_next_far_capturer(&mut self, id: ObjId, arrived: ObjId) {
        let (pos, flag) = (self.pos(id), self.flag_place(id));
        let mut best: Option<(ObjId, usize)> = None;
        for other in self.military(id).far_capturers.clone() {
            let from = self.pos(other);
            if other == arrived || from == pos || self.act(other) != Act::AroundBuilding {
                continue;
            }
            if let Some(way) = self.way_on_foot(from, flag, HELP_FILLING_WAY, false)
                && best.is_none_or(|(_, length)| way.len() < length)
            {
                best = Some((other, way.len()));
            }
        }
        if let Some((attacker, _)) = best {
            self.attacker_goes_on(attacker);
        }
    }

    // Coins and armour

    /// For [`State::goods_wanted_by`](crate::State::goods_wanted_by).
    pub(crate) fn military_wants(&self, id: ObjId, good: Good) -> Wanted {
        let military = self.military(id);
        let (has, coming, wants) = match good {
            Good::Coins => (military.coins, military.ordered_coins.len() as u32, self.wants_coins(id)),
            Good::Armor => (military.armor, military.ordered_armor.len() as u32, self.wants_armor(id)),
            _ => return Wanted::default(),
        };
        let missing = if wants { self.max_coins(id).saturating_sub(has + coming) } else { 0 };
        Wanted { missing, coming }
    }

    fn wants_coins(&self, id: ObjId) -> bool {
        let military = self.military(id);
        let known = military.coins + military.ordered_coins.len() as u32;
        military.coins_allowed && known != self.max_coins(id) && !military.never_occupied
    }

    fn wants_armor(&self, id: ObjId) -> bool {
        let military = self.military(id);
        let known = military.armor + military.ordered_armor.len() as u32;
        military.armor_allowed && known < self.max_coins(id) && !military.never_occupied
    }

    /// Orders coins if there is room for them.
    pub(crate) fn search_coins(&mut self, id: ObjId) {
        if self.wants_coins(id) && self.military(id).coin_timer.is_none() && self.fetch(id, Good::Coins) {
            let wait = ORDER_WAIT + self.rng.rand(ORDER_WAIT_MORE);
            self.military_mut(id).coin_timer = Some(self.events.add(id, wait, ORDER_COIN));
        }
    }

    fn search_armor(&mut self, id: ObjId) {
        if self.settings.options.leather
            && self.wants_armor(id)
            && self.military(id).armor_timer.is_none()
            && self.fetch(id, Good::Armor)
        {
            let wait = ORDER_WAIT + self.rng.rand(ORDER_WAIT_MORE);
            self.military_mut(id).armor_timer = Some(self.events.add(id, wait, ORDER_ARMOR));
        }
    }

    fn fetch(&mut self, id: ObjId, good: Good) -> bool {
        let player = self.node(id).player;
        let fits = |s: &Self, w: ObjId| s.warehouse(w).goods(good) > 0;
        match self.find_warehouse(player, id, fits, false, false, None) {
            Some((warehouse, _)) => self.send_ware(warehouse, good, id).is_some(),
            None => false,
        }
    }

    /// How much the building wants a coin, 0 for not at all; the length of the way is
    /// subtracted.
    pub(crate) fn coin_points(&self, id: ObjId) -> u32 {
        if !self.wants_coins(id) {
            return 0;
        }
        let military = self.military(id);
        let known = military.coins + military.ordered_coins.len() as u32;
        let max_rank = usize::from(self.settings.options.max_rank);
        let pupils = military.troops.iter().filter(|&&s| self.soldier_rank(s) < max_rank).count() as u32;
        10_000 - known * 30 + pupils * 20
    }

    pub(crate) fn armor_points(&self, id: ObjId) -> u32 {
        if !self.wants_armor(id) {
            return 0;
        }
        let military = self.military(id);
        let known = military.armor + military.ordered_armor.len() as u32;
        let without = military.troops.iter().filter(|&&s| !self.fig(s).armored).count() as u32;
        10_000 - known * 30 + without * 20
    }

    pub(super) fn military_takes_ware(&mut self, id: ObjId, ware: ObjId) {
        let coin = self.ware(ware).good == Good::Coins;
        let military = self.military_mut(id);
        if coin { &mut military.ordered_coins } else { &mut military.ordered_armor }.push(ware);
    }

    pub(super) fn military_lost_ware(&mut self, id: ObjId, ware: ObjId) {
        let military = self.military_mut(id);
        military.ordered_coins.retain(|&w| w != ware);
        military.ordered_armor.retain(|&w| w != ware);
    }

    pub(super) fn military_gets_ware(&mut self, id: ObjId, ware: ObjId) {
        let coin = self.ware(ware).good == Good::Coins;
        self.military_lost_ware(id, ware);
        let player = self.node(id).player;
        self.remove_ware_of(player, ware);
        if coin {
            self.military_mut(id).coins += 1;
            self.prepare_promotion(id, false);
        } else {
            self.military_mut(id).armor += 1;
            self.prepare_armoring(id);
        }
    }

    /// `again`: right after a promotion.
    fn prepare_promotion(&mut self, id: ObjId, again: bool) {
        if self.is_first(self.node(id).player) {
            return; // Knights learn by time, and gold is only shown.
        }
        let max_rank = usize::from(self.settings.options.max_rank);
        let military = self.military(id);
        if military.coins > 0
            && military.promotion.is_none()
            && military.troops.iter().any(|&s| self.soldier_rank(s) < max_rank)
        {
            let wait = self.promotion_wait(id, again);
            self.military_mut(id).promotion = Some(self.events.add(id, wait, PROMOTE));
        }
    }

    fn prepare_armoring(&mut self, id: ObjId) {
        let military = self.military(id);
        if military.armor > 0
            && military.armoring.is_none()
            && military.troops.iter().any(|&s| !self.fig(s).armored)
        {
            let wait = self.promotion_wait(id, false);
            self.military_mut(id).armoring = Some(self.events.add(id, wait, PUT_ON_ARMOR));
        }
    }

    fn promotion_wait(&mut self, id: ObjId, again: bool) -> u32 {
        match self.world_pace() {
            Pace::Roots => {
                let least = self.numbers.promotion_pause;
                least + self.rng.rand(3 * least)
            }
            // The time for the next one runs all along, with or without gold.
            Pace::Original => {
                let round = self.promotion_round(id);
                if again { round } else { 1 + self.rng.rand(round) }
            }
        }
    }

    /// Time from one promotion to the next: the bigger the building, the shorter.
    fn promotion_round(&self, id: ObjId) -> u32 {
        let small = self.numbers.promotion_pause;
        let beats = match self.building(id).typ {
            BuildingType::Fortress => 6,
            BuildingType::Watchtower => 11,
            _ => 21,
        };
        (small * beats / 21).max(1)
    }

    /// One coin promotes one soldier of every rank there is, or (an option) only one.
    fn promote_troops(&mut self, id: ObjId) {
        let max_rank = usize::from(self.settings.options.max_rank);
        let troops = &self.military(id).troops;
        let mut chosen = Vec::new();
        if self.settings.options.train_single_soldier {
            chosen.extend(troops.iter().copied().find(|&s| self.soldier_rank(s) < max_rank));
        } else {
            let mut last = max_rank;
            for &soldier in troops.iter().rev() {
                let rank = self.soldier_rank(soldier);
                if rank < last {
                    last = rank;
                    chosen.push(soldier);
                }
            }
        }
        if chosen.is_empty() {
            return;
        }
        self.military_mut(id).troops.retain(|s| !chosen.contains(s));
        for soldier in chosen {
            self.soldier_is_promoted(soldier);
            self.insert_in_troops(id, soldier);
        }
        self.military_mut(id).coins -= 1;
        let player = self.node(id).player;
        self.player_mut(player).change_goods(Good::Coins, -1);
        self.regulate_troops(id);
        self.prepare_promotion(id, true);
        self.search_coins(id);
    }

    /// One of those in the house rises.
    pub(crate) fn promote_in_house(&mut self, id: ObjId, soldier: ObjId) {
        self.military_mut(id).troops.retain(|&s| s != soldier);
        self.soldier_is_promoted(soldier);
        self.insert_in_troops(id, soldier);
        self.regulate_troops(id);
    }

    fn armor_strongest(&mut self, id: ObjId) {
        let without = self.military(id).troops.iter().rev().copied().find(|&s| !self.fig(s).armored);
        let Some(soldier) = without else { return };
        self.military_mut(id).armor -= 1;
        self.fig_mut(soldier).armored = true;
        let (player, rank) = (self.node(id).player, self.soldier_rank(soldier));
        let own = self.player_mut(player);
        own.change_goods(Good::Armor, -1);
        own.stock.armored[rank] += 1;
        self.prepare_armoring(id);
        self.search_armor(id);
    }

    /// What is on its way does not come in, except the piece that is at the door.
    fn stop_deliveries(&mut self, id: ObjId, good: Good) {
        let military = self.military(id);
        let coin = good == Good::Coins;
        let ordered = if coin { &military.ordered_coins } else { &military.ordered_armor }.clone();
        for ware in ordered {
            if self.ware(ware).location != Some(id) {
                self.ware_not_needed(ware);
                self.military_lost_ware(id, ware);
            }
        }
    }

    // Everything else

    /// A stone from a catapult hits the building.
    pub(crate) fn hit_by_stone(&mut self, id: ObjId) {
        const ARMOR_HELPS: u32 = 30;
        let (player, pos) = (self.node(id).player, self.pos(id));
        for _ in 0..self.numbers.catapult_damage {
            if self.military(id).troops.is_empty() {
                break;
            }
            let soldier = self.military_mut(id).troops.remove(0);
            if self.fig(soldier).armored && self.rng.rand(100) < ARMOR_HELPS {
                self.soldier_loses_armor(soldier);
                self.insert_in_troops(id, soldier);
            } else {
                self.note(Note::SoldierDied { player, by: None, rank: self.soldier_rank(soldier), at: pos });
                self.figure_leaves_stock(soldier);
                self.destroy(soldier);
            }
        }
        if !self.military(id).troops.is_empty() {
            self.regulate_troops(id);
        }
        self.message(player, Message::CatapultFires, Some(pos));
    }

    /// Attacks, coins, armour and troop limits. The place lies on the map, nothing else is
    /// checked yet.
    pub(crate) fn military_command(&mut self, player: u8, command: &Command) -> Result<(), Refused> {
        let own = |s: &Self, at: Pt| {
            let id = s.own_building(player, at)?;
            if s.is_military(id) { Ok(id) } else { Err(Refused::NothingThere) }
        };
        match *command {
            Command::Attack { at, soldiers, strong } => self.attack(player, at, soldiers, strong)?,
            Command::SeaAttack { at, soldiers, strong } => self.attack_by_sea(player, at, soldiers, strong)?,
            Command::CoinsAllowed { at, on } => {
                let id = own(self, at)?;
                if std::mem::replace(&mut self.military_mut(id).coins_allowed, on) != on {
                    if on {
                        self.search_coins(id);
                    } else {
                        self.stop_deliveries(id, Good::Coins);
                    }
                }
            }
            Command::ArmorAllowed { at, on } => {
                let id = own(self, at)?;
                if std::mem::replace(&mut self.military_mut(id).armor_allowed, on) != on {
                    if on {
                        self.search_armor(id);
                    } else {
                        self.stop_deliveries(id, Good::Armor);
                    }
                }
            }
            Command::TroopLimit { at, rank, count } => {
                let id = own(self, at)?;
                let limit = self.military_mut(id).limits.get_mut(usize::from(rank)).ok_or(Refused::Value)?;
                *limit = count;
                self.regulate_troops(id);
            }
            _ => return Err(Refused::NothingThere),
        }
        Ok(())
    }

    /// The options `demolition_ban` can forbid to pull down a military building.
    pub fn may_be_demolished(&self, id: ObjId) -> bool {
        if !self.is_military(id) {
            return true;
        }
        match self.settings.options.demolition_ban {
            DemolitionBan::Off => true,
            DemolitionBan::UnderAttack => self.building(id).garrison.attackers.is_empty(),
            DemolitionBan::NearBorder => self.military(id).border != Border::Near,
        }
    }

    /// Far from any enemy, and its land would stay the player's without it: it can be
    /// pulled down.
    pub fn is_useless(&self, id: ObjId) -> bool {
        let military = self.military(id);
        military.border == Border::Far && !military.never_occupied && !self.destruction_changes_land(id)
    }
}
