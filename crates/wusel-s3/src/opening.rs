// SPDX-License-Identifier: GPL-3.0-or-later

//! Plays the beginning of a game: puts a list of buildings at sensible places
//! around the start. Only for tests and for trying things out, until there is
//! a computer player. [`play`] orders a few houses at once, [`Settlement`]
//! builds a complete economy within an hour.

use crate::arena::MovableId;
use crate::command::Command;
use crate::geo::{Dir, Pos, rings};
use crate::ground::{Crop, Standing};
use crate::kinds::{BuildingKind, MovableKind, People, Resource};
use crate::search::Goal;
use crate::read::Reader;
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
const EVERYTHING: [BuildingKind; 45] = {
    use BuildingKind::*;
    [
        Lumberjack, Sawmill, Stonecutter, Lumberjack, SmallResidence, Farm, MediumResidence, Forester,
        // tools
        CoalMine, IronMine, IronMelt, Toolsmith, Fisher, Waterworks, Farm, Stonecutter, Lumberjack,
        // food
        Mill, Baker, MediumResidence, PigFarm, Slaughterhouse, CoalMine, Farm, Fisher, IronMine,
        // weapons and gold
        Weaponsmith, GoldMine, GoldMelt, BigResidence, CharcoalBurner, Stock, Waterworks, Farm, Forester,
        // what only some have
        Winegrower, Brewery, RiceFarm, SulfurMine, GemsMine, Beekeeping, Distillery, MeadBrewery, Laboratory,
        // for trade
        DonkeyFarm,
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

/// What a mine at `p` would find.
fn resources_below(w: Reader<'_>, data: &crate::data::BuildingData, resource: Resource, p: Pos) -> u32 {
    data.blocked_at(p).map(|q| w.g.resource(q)).filter(|r| r.0 == resource).map(|r| r.1 as u32).sum()
}

/// A place close to the start, with little to dig, and with trees or stones
/// around if they are needed.
pub fn best_site(w: Reader<'_>, player: u8, kind: BuildingKind) -> Option<Pos> {
    let start = w.s.players.get(player as usize)?.start;
    let data = crate::data::building(w.s.players[player as usize].people, kind)?;
    let goal = match kind {
        BuildingKind::Lumberjack => Some(Goal::Harvest(Crop::Tree)),
        BuildingKind::Stonecutter => Some(Goal::Harvest(Crop::Stone)),
        BuildingKind::Fisher => Some(Goal::Shore),
        BuildingKind::Waterworks => Some(Goal::River),
        BuildingKind::Farm => Some(Goal::Plant(Crop::Corn)),
        BuildingKind::Winegrower => Some(Goal::Plant(Crop::Wine)),
        BuildingKind::RiceFarm => Some(Goal::Plant(Crop::Rice)),
        BuildingKind::Beekeeping => Some(Goal::Plant(Crop::Hive)),
        BuildingKind::Forester => Some(Goal::Plant(Crop::Tree)),
        _ => None,
    };
    // from here everybody comes
    let home = rings(start, 1, 12).find(|&p| !w.g.is_blocked(p) && w.g.standing(p) == Standing::Nobody)?;
    let mut best: Option<(i32, Pos)> = None;
    let every = if data.mine { 1 } else { 3 };
    for p in rings(start, 4, FAR_AWAY).step_by(every) {
        if best.is_some() && !data.mine && start.distance(p) > FARTHEST {
            break;
        }
        let Some(effort) = w.site_effort(player, kind, p) else { continue };
        if !w.g.connected(home, p.plus(data.door), false) {
            continue;
        }
        let mut score = -start.distance(p) - 2 * effort as i32;
        if let Some((resource, _)) = kind.mined() {
            let found = resources_below(w, data, resource, p);
            if found == 0 {
                continue;
            }
            score += found.min(400) as i32;
        }
        if let Some(goal) = goal {
            let center = p.plus(data.work_center);
            let who = crate::path::Walker { pos: p.plus(data.door), player, own_ground: true, ship: false };
            let places = rings(center, 0, data.work_radius - 1).filter(|&q| w.fits(goal, q, who)).count();
            if places == 0 {
                continue;
            }
            score += 3 * places.min(20) as i32;
        }
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, p));
        }
    }
    best.map(|b| b.1)
}
