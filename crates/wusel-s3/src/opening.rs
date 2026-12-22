// SPDX-License-Identifier: GPL-3.0-or-later

//! Plays the first minutes of a game: puts a list of buildings at sensible
//! places around the start. Only for tests and for trying things out, until
//! there is a computer player.

use crate::command::Command;
use crate::geo::{Pos, rings};
use crate::ground::{Crop, Standing};
use crate::kinds::BuildingKind;
use crate::search::Goal;
use crate::state::{State, World};

/// How far from the start to build.
const FARTHEST: i32 = 34;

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
        let at = state.with(|w| best_site(w, player, kind)).flatten()?;
        state.apply(player, &Command::Build { kind, at }).ok()?;
        Some(at)
    };
    list.iter().map(order).collect()
}

/// A place close to the start, with little to dig, and with trees or stones
/// around if they are needed.
pub fn best_site(w: &World<'_>, player: u8, kind: BuildingKind) -> Option<Pos> {
    let start = w.s.players.get(player as usize)?.start;
    let data = crate::data::building(w.s.players[player as usize].people, kind)?;
    let goal = match kind {
        BuildingKind::Lumberjack => Some(Goal::Harvest(Crop::Tree)),
        BuildingKind::Stonecutter => Some(Goal::Harvest(Crop::Stone)),
        BuildingKind::Fisher => Some(Goal::Shore),
        BuildingKind::Waterworks => Some(Goal::River),
        _ => None,
    };
    // from here everybody comes
    let home = rings(start, 1, 12).find(|&p| !w.g.is_blocked(p) && w.g.standing(p) == Standing::Nobody)?;
    let mut best: Option<(i32, Pos)> = None;
    for p in rings(start, 4, FARTHEST).step_by(3) {
        let Some(effort) = w.site_effort(player, kind, p) else { continue };
        if !w.g.connected(home, p.plus(data.door), false) {
            continue;
        }
        let mut score = -start.distance(p) - 2 * effort as i32;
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
