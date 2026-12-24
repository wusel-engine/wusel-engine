// SPDX-License-Identifier: GPL-3.0-or-later

//! A match in which somebody tries things: houses, people, goods and land by hand while it runs, for
//! any player. It is a cheat like the others ([`Trick::Change`](crate::cheats::Trick::Change)): an
//! order that happens in the same tick everywhere, that replays repeat, and after which the match
//! counts for nothing. How it is done, each game's rules know themselves (their `sandbox`).

use crate::{GameId, Match, Part};
use serde::{Deserialize, Serialize};
use wusel_s2::geometry::Pt;

/// What is put where. The numbers are those that the game of the player has for its things.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    /// A finished house or a new site.
    House { kind: u16, site: bool },
    People { kind: u16, count: u16 },
    /// Where goods lie on the land they lie there, else they are in the closest storehouse.
    Goods { kind: u16, count: u16 },
    /// The land around belongs to the player. (In Settlers I and II it always follows the houses.)
    Land { radius: u16 },
    /// What stands there is gone, whoever's it is.
    Clear,
}

fn s2_house(n: u16) -> Option<wusel_s2::data::BuildingType> {
    wusel_s2::data::BuildingType::ALL.get(usize::from(n)).copied()
}

fn s2_job(n: u16) -> Option<wusel_s2::data::Job> {
    wusel_s2::data::Job::ALL.get(usize::from(n)).copied()
}

fn s2_good(n: u16) -> Option<wusel_s2::data::Good> {
    wusel_s2::data::Good::ALL.get(usize::from(n)).copied()
}

/// `player` counts from 1 here and below.
fn in_s4(g: &mut wusel_game::game::Game, player: u8, at: [u16; 2], change: Change) -> bool {
    let at = wusel_game::grid::Pos::new(at[0].into(), at[1].into());
    match change {
        Change::House { kind, site } => g.put_house(player, kind, at, site),
        Change::People { kind, count } => g.put_people(player, kind, at, count),
        Change::Goods { kind, count } => u8::try_from(kind).is_ok_and(|good| g.put_goods(good, at, count)),
        Change::Land { radius } => g.put_land(player, at, radius),
        Change::Clear => g.take_away(at),
    }
}

fn in_s2(g: &mut wusel_s2::State, player: u8, at: Pt, change: Change) -> bool {
    let Some(player) = player.checked_sub(1) else { return false };
    match change {
        Change::House { kind, site } => s2_house(kind).is_some_and(|typ| g.put_house(player, typ, at, site)),
        Change::People { kind, count } => s2_job(kind).is_some_and(|job| g.put_people(player, job, at, count)),
        Change::Goods { kind, count } => s2_good(kind).is_some_and(|good| g.put_goods(player, good, at, count)),
        Change::Land { .. } => false,
        Change::Clear => g.take_away(at),
    }
}

fn in_s3(g: &mut wusel_s3::State, player: u8, at: [u16; 2], change: Change) -> bool {
    use wusel_s3::kinds::{BuildingKind, Good, MovableKind};
    let Some(player) = player.checked_sub(1) else { return false };
    let at = wusel_s3::geo::at(at[0].into(), at[1].into());
    let done = g.with(|w| match change {
        Change::House { kind, site } => BuildingKind::ALL.get(usize::from(kind)).is_some_and(|&k| w.put_house(player, k, at, site)),
        Change::People { kind, count } => MovableKind::ALL.get(usize::from(kind)).is_some_and(|&k| w.put_people(player, k, at, count)),
        Change::Goods { kind, count } => Good::ALL.get(usize::from(kind)).is_some_and(|&good| w.put_goods(good, at, count)),
        Change::Land { radius } => w.put_land(player, at, radius),
        Change::Clear => w.take_away(at),
    });
    done == Some(true)
}

fn in_wl(g: &mut wusel_wl::State, player: u8, at: [u16; 2], change: Change) -> bool {
    use wusel_formats_wl::model::{BuildingId, WareId, WorkerId};
    let at = Pt::new(at[0], at[1]);
    match change {
        Change::House { kind, site } => g.put_house(player, BuildingId(kind), at, site),
        Change::People { kind, count } => g.put_people(player, WorkerId(kind), at, count),
        Change::Goods { kind, count } => g.put_goods(player, WareId(kind), at, count),
        Change::Land { radius } => g.put_land(player, at, radius),
        Change::Clear => g.take_away(at),
    }
}

impl Match {
    /// Whether it was possible. `at` counts as in the only game of the match, with several games as
    /// in Settlers IV.
    pub(crate) fn change(&mut self, player: u8, at: [u16; 2], change: Change) -> bool {
        let game = if change == Change::Clear { self.game_of_place(at) } else { Some(self.game_of(player)) };
        match (&mut self.part, game) {
            (Part::S4(g), _) => in_s4(g, player, at, change),
            (Part::S2(g), _) => in_s2(g, player, Pt::new(at[0], at[1]), change),
            (Part::S3(g), _) => in_s3(g, player, at, change),
            (Part::Wl(g), _) => in_wl(g, player, at, change),
            (Part::Mixed(m), Some(GameId::S1 | GameId::S2)) => {
                let node = m.rest.grid.node(wusel_game::grid::Pos::new(at[0].into(), at[1].into()));
                m.s2.as_mut().is_some_and(|g| in_s2(g, player, node, change))
            }
            (Part::Mixed(m), Some(GameId::S3)) => m.s3.as_mut().is_some_and(|(g, _)| in_s3(g, player, at, change)),
            (Part::Mixed(m), Some(_)) => in_s4(&mut m.s4, player, at, change),
            (Part::Mixed(_), None) => false,
        }
    }

    /// Whose rules know what stands at a place. What belongs to nobody is Settlers IV's.
    fn game_of_place(&self, at: [u16; 2]) -> Option<GameId> {
        let Part::Mixed(m) = &self.part else { return Some(self.game_of(1)) };
        let at = wusel_game::grid::Pos::new(at[0].into(), at[1].into());
        if !m.s4.world.inside(at) {
            return None;
        }
        let here = |player: u8, game: GameId| player > 0 && self.game_of(player) == game;
        if let Some(g) = m.s2()
            && let Some(id) = g.node_at(m.rest.grid.node(at))
            && !g.is_guest(g.node(id).player)
        {
            return Some(GameId::S2);
        }
        if let Some(r) = m.s3().and_then(|g| g.read()) {
            let p = wusel_s3::geo::at(at.x, at.y);
            let house = r.building_at(p).and_then(|id| r.s.buildings.get(id)).map(|b| b.player);
            let owner = r.movable_at(p).map(|m| m.player).or(house);
            if owner.is_some_and(|o| here(o + 1, GameId::S3)) || owner.is_none() && r.stacks_at(p).next().is_some() {
                return Some(GameId::S3);
            }
        }
        let owner = m.s4.thing_at(at).map(|(_, owner, _)| owner);
        owner.is_none_or(|o| o == 0 || here(o, GameId::S4)).then_some(GameId::S4)
    }
}
