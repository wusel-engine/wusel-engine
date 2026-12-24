// SPDX-License-Identifier: GPL-3.0-or-later

//! What the rules know about a place of the map, for whoever looks for a fault: the ground, whose
//! it is, and all that stands or walks there, as it is stored.

use crate::{GameId, Match, Part, S2, S3, Wl};
use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_game::grid::Pos;

/// All about one place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spot {
    /// The kinds of ground around it.
    pub ground: String,
    pub height: u8,
    /// Player from 1 on, 0 = nobody.
    pub owner: u8,
    /// Other marks of the place.
    pub marks: String,
    /// Buildings first, then everything else.
    pub things: Vec<String>,
}

/// Longer descriptions (a warehouse knows a lot) are cut.
const LONGEST: usize = 700;

fn told(thing: &impl std::fmt::Debug) -> String {
    let mut s = format!("{thing:?}");
    if let Some((at, _)) = s.char_indices().nth(LONGEST) {
        s.truncate(at);
        s.push('…');
    }
    s
}

impl Match {
    /// The place `at` in the coordinates of this game's rules; `None` outside of the map, or if
    /// nobody plays this game here.
    pub fn spot(&self, game: GameId, at: (u16, u16)) -> Option<Spot> {
        match game {
            GameId::S4 => of_s4(self.s4()?, at),
            GameId::S1 | GameId::S2 => of_s2(self.s2()?, at),
            GameId::S3 => {
                // (the land of a match with several games is that of Settlers IV)
                let land = match &self.part {
                    Part::Mixed(m) => Some(of_land(&m.s4, at)?),
                    _ => None,
                };
                of_s3(self.s3()?, at, land)
            }
            GameId::Wl => of_wl(self.wl()?, at),
        }
    }

    /// How many people, animals, ships and carts there are, of all players and all games.
    pub fn crowd(&self) -> usize {
        let s4 = |g: &Game| g.entities.iter().filter(|e| e.alive && matches!(e.kind, Kind::Settler(_) | Kind::Vehicle(_))).count();
        let s2 = |g: &S2| g.objects().iter().filter(|(_, o)| matches!(o.kind, wusel_s2::object::Kind::Figure(_) | wusel_s2::object::Kind::Ship(_))).count();
        let s3 = |g: &S3| g.movables.iter().count();
        match &self.part {
            Part::S4(g) => s4(g),
            Part::S2(g) => s2(g),
            Part::S3(g) => s3(g),
            Part::Wl(g) => g.things().filter(|(id, _)| g.as_bob(*id).is_some()).count(),
            Part::Mixed(m) => s4(&m.s4) + m.s2().map_or(0, s2) + m.s3().map_or(0, s3),
        }
    }
}

fn of_land(g: &Game, (x, y): (u16, u16)) -> Option<Spot> {
    let p = Pos::new(i32::from(x), i32::from(y));
    if !g.world.inside(p) {
        return None;
    }
    let (w, i) = (&g.world, g.world.idx(p));
    let marks = format!("flags {:#04x}, shade {:#04x}, walk {:#04x}, resource {:#04x}, object {} ({})", w.flags[i], w.shade[i], w.walk[i], w.resource[i], w.deco[i], w.deco_stage[i]);
    Some(Spot { ground: w.ground[i].to_string(), height: w.height[i], owner: w.owner[i], marks, things: Vec::new() })
}

fn of_s4(g: &Game, at: (u16, u16)) -> Option<Spot> {
    let mut spot = of_land(g, at)?;
    let p = Pos::new(i32::from(at.0), i32::from(at.1));
    let covers = |e: &wusel_game::entity::Entity| match &e.kind {
        Kind::Building(b) => {
            // (no building reaches farther)
            e.pos.dist(p) <= 8
                && g.building_info(e.tribe, b.btype).is_some_and(|info| info.footprint.cells(info.hotspot).any(|(dx, dy)| e.pos.offset(dx, dy) == p))
        }
        _ => e.pos == p,
    };
    let mut here: Vec<_> = g.entities.iter().filter(|e| e.alive && covers(e)).collect();
    here.sort_by_key(|e| !matches!(e.kind, Kind::Building(_)));
    spot.things = here.into_iter().map(told).collect();
    Some(spot)
}

fn of_s2(g: &S2, (x, y): (u16, u16)) -> Option<Spot> {
    use wusel_s2::object::Kind;
    let (w, p) = (&g.world, wusel_s2::geometry::Pt::new(x, y));
    if !w.size().contains(p) {
        return None;
    }
    let mut things = Vec::new();
    if let Some(id) = w.object(p) {
        // (large buildings point to themselves from the places they cover)
        let real = match g.obj(id).map(|o| &o.kind) {
            Some(Kind::Extension(real)) => *real,
            _ => id,
        };
        things.extend(g.obj(real).map(told));
    }
    things.extend(w.figures(p).iter().filter_map(|id| g.obj(*id)).map(told));
    let marks = format!("roads {:?}, reserved {}", w.roads(p), w.reserved(p));
    Some(Spot { ground: told(&w.around(p)), height: w.height(p), owner: w.owner(p), marks, things })
}

fn of_s3(g: &S3, (x, y): (u16, u16), land: Option<Spot>) -> Option<Spot> {
    use wusel_s3::ground::Ground;
    let p = wusel_s3::geo::at(i32::from(x), i32::from(y));
    let mut spot = match land {
        Some(spot) => spot,
        None => {
            let land = g.land()?;
            let p = land.wrap(p)?;
            let owner = g.read_on(land).owner(p).map_or(0, |o| o + 1);
            Spot { ground: told(&land.landscape(p)), height: land.height(p), owner, ..Spot::default() }
        }
    };
    spot.things.extend(g.buildings.iter().filter(|b| b.data().area_at(b.pos).any(|q| q == p)).map(told));
    spot.things.extend(g.movables.iter().filter(|m| m.visible && m.pos == p).map(told));
    Some(spot)
}

fn of_wl(g: &Wl, (x, y): (u16, u16)) -> Option<Spot> {
    let p = wusel_wl::ground::Pt { x, y };
    if !g.ground.size.contains(p) {
        return None;
    }
    let n = &g.ground[p];
    let ids = n.standing.iter().map(|s| s.id).chain(n.bobs.iter().copied());
    let things = ids.filter_map(|id| g.thing(id)).map(told).collect();
    let marks = format!("caps {:#04x} of {:#04x}, resource {:?} {} of {}, border {}", n.caps, n.max_caps, n.resource, n.amount, n.at_first, n.border);
    Some(Spot { ground: told(&g.ground.terrains_around(p)), height: n.height, owner: n.owner, marks, things })
}
