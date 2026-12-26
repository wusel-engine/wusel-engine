// SPDX-License-Identifier: GPL-3.0-or-later

//! Plays the beginning of a game: puts a list of buildings at sensible places
//! around the start. Only for tests and for trying things out, until there is
//! a computer player. [`play`] orders a few houses at once, [`Settlement`]
//! builds a complete economy within an hour.

use crate::arena::{BuildingId, MovableId};
use crate::building::Building;
use crate::building::trade::{Amount, WAYPOINTS};
use crate::command::Command;
use crate::geo::{Dir, Pos, rings};
use crate::ground::Standing;
use crate::kinds::{BuildingKind, Good, MovableKind, People};
use crate::path::Walker;
use crate::read::Reader;
use crate::search::Goal;
use crate::state::State;

/// How far from the start to build. Pioneers go so far, too.
const FARTHEST: i32 = 34;
/// Places that are farther away, for mines and when there is nothing closer.
const FAR_AWAY: i32 = 60;

/// Wood, stone and beds.
pub const FIRST: [BuildingKind; 6] = [
    BuildingKind::Lumberjack,
    BuildingKind::Sawmill,
    BuildingKind::Stonecutter,
    BuildingKind::Lumberjack,
    BuildingKind::Forester,
    BuildingKind::SmallResidence,
];

/// Orders all buildings of the list; returns the places, or `None` for those
/// that found no room.
pub fn play(state: &mut State, player: u8, list: &[BuildingKind]) -> Vec<Option<Pos>> {
    let order = |&kind: &BuildingKind| {
        let at = state.with(|w| best_site(w.read(), player, kind)).flatten()?;
        state.apply(player, &Command::Build { kind, at }).ok()?;
        Some(at)
    };
    list.iter().map(order).collect()
}

/// Everything from the tree to the sword and the ingot of gold, in an order
/// that never needs what cannot be made yet. Houses a people does not have are
/// left out.
const EVERYTHING: [BuildingKind; 54] = {
    use BuildingKind::*;
    [
        // (water is in few places, which others would take)
        Lumberjack, Sawmill, Stonecutter, Lumberjack, SmallResidence, Waterworks, Farm, MediumResidence, Forester,
        // tools
        CoalMine, IronMine, IronMelt, Toolsmith, Fisher, Farm, Stonecutter, Lumberjack,
        // food
        Mill, Baker, MediumResidence, PigFarm, Slaughterhouse, CoalMine, Farm, Fisher, IronMine,
        // weapons and gold
        Weaponsmith, GoldMine, GoldMelt, BigResidence, CharcoalBurner, Stock, Waterworks, Farm, Forester,
        // what only some have
        Winegrower, Brewery, RiceFarm, SulfurMine, GemsMine, Beekeeping, Distillery, MeadBrewery, Laboratory,
        AgaveFarm, AgaveDistillery, SunflowerFarm, OilPress,
        // for war, magic and trade
        Barrack, Tower, Temple, DonkeyFarm, MarketPlace, BigTemple,
    ]
};

/// Builds a whole economy, a few houses at a time.
#[derive(Clone, Debug)]
pub struct Settlement {
    player: u8,
    /// Houses to build, and how often each was tried in vain.
    list: Vec<(BuildingKind, u8)>,
    /// Houses there is no place for.
    pub left_out: Vec<BuildingKind>,
    /// Pioneers were sent to take more land.
    has_pioneers: bool,
}

impl Settlement {
    /// Milliseconds of the game between two turns.
    pub const PERIOD: u32 = 5000;
    const MOST_SITES: usize = 3;
    /// Mountains and stones do not come nearer, but trees grow and houses
    /// fall, so it is worth trying again.
    const TRIES: u8 = 40;
    const PIONEERS: u16 = 4;

    pub fn new(player: u8, people: People) -> Self {
        let kinds = EVERYTHING.iter().filter(|&&k| crate::data::building(people, k).is_some());
        let list = kinds.map(|&k| (k, 0)).collect();
        Settlement { player, list, left_out: Vec::new(), has_pioneers: false }
    }

    /// Orders the next house, if not too many are begun.
    pub fn turn(&mut self, state: &mut State) {
        if !self.has_pioneers {
            self.send_pioneers(state);
        }
        self.trade(state);
        self.move_work(state);
        let sites = state.buildings.iter().filter(|b| b.player == self.player && !b.is_finished()).count();
        if sites >= Self::MOST_SITES || self.list.is_empty() {
            return;
        }
        let (kind, tries) = self.list.remove(0);
        if play(state, self.player, &[kind])[0].is_none() {
            match tries + 1 {
                Self::TRIES.. => self.left_out.push(kind),
                tries => self.list.insert(self.list.len().min(3), (kind, tries)),
            }
        }
    }

    /// Market places send planks to the start of the player, again and again,
    /// so that the donkeys have something to carry.
    fn trade(&self, state: &mut State) {
        let is_new = |b: &&Building| {
            let is_market = b.player == self.player && b.kind == BuildingKind::MarketPlace && b.is_finished();
            is_market && b.trade().is_some_and(|t| t.destination().is_none())
        };
        let markets: Vec<BuildingId> = state.buildings.iter().filter(is_new).map(|b| b.id).collect();
        let at = state.players.get(self.player as usize).map(|p| p.start);
        for building in markets {
            let route = Command::SetWaypoint { building, number: WAYPOINTS as u8 - 1, at };
            let goods = Command::OrderTrade { building, good: Good::Plank, amount: Amount::Unlimited };
            // tried again in the next turn if it fails
            let _ = state.apply(self.player, &route).and_then(|()| state.apply(self.player, &goods));
        }
    }

    /// Woodcutters and stonecutters who find nothing any more go to the nearest trees and stones, as a
    /// player would send them. Stones do not grow: once those around the first stonecutter are gone, all
    /// sites wait for stones, the next stonecutter's, too, and with three of them nothing is begun any more.
    fn move_work(&self, state: &mut State) {
        let gathers = |b: &&Building| matches!(b.kind, BuildingKind::Lumberjack | BuildingKind::Stonecutter);
        let own = state.buildings.iter().filter(|b| b.player == self.player && b.is_finished() && b.cannot_work);
        let idle: Vec<BuildingId> = own.filter(gathers).map(|b| b.id).collect();
        for building in idle {
            let center = state.with(|w| more_work(w.read(), building)).flatten();
            if let Some(center) = center {
                // tried again in the next turn if it fails
                let _ = state.apply(self.player, &Command::SetWorkCenter { building, center });
            }
        }
    }

    /// As soon as there are enough people, some of them take land all around.
    fn send_pioneers(&mut self, state: &mut State) {
        let Some(start) = state.players.get(self.player as usize).map(|p| p.start) else { return };
        let own = |state: &State, kind| -> Vec<MovableId> {
            state.movables.iter().filter(|m| m.player == self.player && m.kind == kind).map(|m| m.id).collect()
        };
        if own(state, MovableKind::Bearer).len() < 6 * Self::PIONEERS as usize {
            return;
        }
        let (from, to, count) = (MovableKind::Bearer, MovableKind::Pioneer, Self::PIONEERS);
        self.has_pioneers = state.apply(self.player, &Command::Convert { from, to, count, at: start }).is_ok();
        for (i, id) in own(state, MovableKind::Pioneer).into_iter().enumerate() {
            let at = Some(start.steps(Dir::ALL[i % 6], FARTHEST));
            // where there is no land, one stays at home
            let _ = state.apply(self.player, &Command::Work { movables: vec![id], at });
        }
    }

    pub fn is_done(&self) -> bool {
        self.list.is_empty()
    }
}

/// The nearest place around a building where its worker finds something to do.
fn more_work(w: Reader<'_>, building: BuildingId) -> Option<Pos> {
    let b = w.s.buildings.get(building)?;
    let goal = Goal::of(b.kind)?;
    let door = b.door();
    let who = Walker { pos: door, player: b.player, own_ground: true, ship: false, large: false };
    rings(b.pos, 0, FAR_AWAY).find(|&p| w.fits(goal, p, who) && w.g.connected(door, p, false))
}

/// A place close to the start, with little to dig, and with trees or stones
/// around if they are needed.
pub fn best_site(w: Reader<'_>, player: u8, kind: BuildingKind) -> Option<Pos> {
    let start = w.s.players.get(player as usize)?.start;
    let data = crate::data::building(w.s.players[player as usize].people, kind)?;
    let needs_places = Goal::of(kind).is_some();
    // from here everybody comes
    let home = rings(start, 1, 12).find(|&p| !w.g.is_blocked(p) && w.g.standing(p) == Standing::Nobody)?;
    let mut best: Option<(i32, Pos)> = None;
    let every = if data.mine { 1 } else { 3 };
    for p in rings(start, 4, FAR_AWAY).step_by(every) {
        if best.is_some() && !data.mine && start.distance(p) > FARTHEST {
            break;
        }
        // Houses may stand right at a river, but there is not much of it: it is left to the waterworks,
        // without whose water there is no bread and no pig.
        if data.border.iter().any(|&o| w.g.landscape(p.plus(o)).is_river()) {
            continue;
        }
        let Some(site) = w.site(player, kind, p) else { continue };
        let is_useless = (data.mine && site.resources == 0) || (needs_places && site.work_places == 0);
        if is_useless || !w.g.connected(home, p.plus(data.door), false) {
            continue;
        }
        let gain = site.resources.min(400) + 3 * site.work_places.min(20);
        let score = gain as i32 - start.distance(p) - 2 * site.effort as i32;
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, p));
        }
    }
    best.map(|b| b.1)
}
