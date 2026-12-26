// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What players do to the map: flags, roads, building sites, and tearing them down.
//!
//! Every function checks the rules itself and changes nothing when it answers with
//! [`Refused`], so a computer player may call them as freely as a person.

use crate::State;
use crate::commands::Refused;
use crate::data::{BuildingType, Quality};
use crate::geometry::{Dir, Pt};
use crate::notes::Note;
use crate::object::Kind;
use crate::roads::RoadKind;
use crate::settings::Control;
use crate::world::RoadLook;

impl State {
    /// Puts up a flag. It is no error when there is one already.
    pub fn set_flag(&mut self, player: u8, p: Pt) -> Result<(), Refused> {
        if self.quality(p, player) == Quality::Nothing || self.flag_next_to(p) {
            return Err(Refused::Place);
        }
        if self.flag_at(p).is_none() {
            self.destroy_at(p);
            self.new_flag(p, player);
            self.update_quality_around(p);
            self.note(Note::FlagChanged { at: p });
        }
        Ok(())
    }

    /// Takes a flag away, with its roads and the building behind it.
    pub fn destroy_flag(&mut self, player: u8, p: Pt) -> Result<(), Refused> {
        let flag = self.own_flag(player, p)?;
        if let Some(building) = self.building_at(self.world.next(p, Dir::NW))
            && self.building(building).typ.is_military()
            && !self.may_be_demolished(building)
        {
            return Err(Refused::Demolition);
        }
        if self.as_first_original(player) {
            self.join_roads_at(flag);
        }
        self.destroy_attached_building(flag);
        self.destroy_at(p);
        self.update_quality_around(p);
        self.note(Note::FlagChanged { at: p });
        Ok(())
    }

    pub(crate) fn own_flag(&self, player: u8, p: Pt) -> Result<crate::arena::ObjId, Refused> {
        let flag = self.flag_at(p).ok_or(Refused::NothingThere)?;
        if self.node(flag).player == player { Ok(flag) } else { Err(Refused::NotYours) }
    }

    /// Could the player order this building here?
    pub fn may_build(&self, player: u8, typ: BuildingType, p: Pt) -> Result<(), Refused> {
        if !self.knows_building(player, typ) {
            return Err(Refused::Forbidden);
        }
        if !self.quality(p, player).fits(self.needs(player, typ)) {
            return Err(Refused::Place);
        }
        if typ.is_military() && self.military_building_near(p, player) {
            return Err(Refused::MilitaryNear);
        }
        if typ == BuildingType::Catapult && !self.may_build_catapult(player) {
            return Err(Refused::TooMany);
        }
        Ok(())
    }

    /// Is there a military building, its site or a headquarters of this player close by? Harbours do
    /// not count, a colony is too small for that.
    pub fn military_building_near(&self, p: Pt, player: u8) -> bool {
        self.world.size().around(p, self.book(player).military_distance).into_iter().any(|q| {
            let typ = self.object_at(q).and_then(|id| match &self.get(id).kind {
                Kind::Building(b) => Some(b.typ),
                Kind::Site(s) => Some(s.typ),
                _ => None,
            });
            let counts = |t: BuildingType| t.is_military() || t == BuildingType::Headquarters;
            typ.is_some_and(counts) && self.world.owner(q) == player + 1
        })
    }

    /// The room there is for another building instead of the one a player of the first game has here. Those that hold
    /// land stay.
    pub fn room_for_another(&self, p: Pt, player: u8) -> Option<Quality> {
        let id = self.object_at(p).filter(|_| self.is_first(player))?;
        let typ = match &self.get(id).kind {
            Kind::Building(b) if !b.typ.is_military() && b.typ != BuildingType::Headquarters => b.typ,
            Kind::Site(s) => s.typ,
            _ => return None,
        };
        (self.node(id).player == player).then(|| self.needs(player, typ))
    }

    /// May the player put up this building instead of the one he has here?
    fn may_replace(&self, player: u8, typ: BuildingType, p: Pt) -> Result<(), Refused> {
        let room = self.room_for_another(p, player).ok_or(Refused::Place)?;
        if !self.knows_building(player, typ) {
            return Err(Refused::Forbidden);
        }
        if !room.fits(self.needs(player, typ)) {
            return Err(Refused::Place);
        }
        // (The site of a military building may be there itself.)
        let same = |id| matches!(&self.get(id).kind, Kind::Site(s) if s.typ.is_military());
        if typ.is_military() && !self.object_at(p).is_some_and(same) && self.military_building_near(p, player) {
            return Err(Refused::MilitaryNear);
        }
        Ok(())
    }

    pub fn build(&mut self, player: u8, typ: BuildingType, p: Pt) -> Result<(), Refused> {
        if self.room_for_another(p, player).is_some() {
            self.may_replace(player, typ, p)?;
            self.destroy_at(p);
        } else {
            self.may_build(player, typ, p)?;
        }
        self.destroy_at(p);
        self.new_site(typ, p, player);
        self.update_quality_around(p);
        self.note(Note::NodeChanged { at: p });
        self.note(Note::SitePlaced { player, at: p, building: typ });
        Ok(())
    }

    /// Pulls down a building or gives up a site.
    pub fn destroy_building(&mut self, player: u8, p: Pt) -> Result<(), Refused> {
        let id = self.object_at(p).ok_or(Refused::NothingThere)?;
        let military = match &self.get(id).kind {
            Kind::Building(b) => b.typ.is_military(),
            Kind::Site(_) => false,
            _ => return Err(Refused::NothingThere),
        };
        if self.node(id).player != player {
            return Err(Refused::NotYours);
        }
        if military && !self.may_be_demolished(id) {
            return Err(Refused::Demolition);
        }
        self.destroy_at(p);
        self.update_quality_around(p);
        Ok(())
    }

    /// Builds a road from an own flag. At its end a flag is put up if there is none.
    pub fn build_road(&mut self, player: u8, start: Pt, route: &[Dir], boats: bool) -> Result<(), Refused> {
        let checked = self.check_road(player, start, route, boats);
        if let Err(reason) = checked {
            if reason != Refused::Exists {
                self.note(Note::RoadFailed { player, at: start, dir: route.first().copied() });
            }
            return Err(reason);
        }
        let end = self.world.size().follow(start, route);
        self.clear_for_road(start);
        let look = if boats { RoadLook::Boat } else { RoadLook::Normal };
        let mut p = start;
        for &dir in route {
            self.world.set_road(p, dir, look);
            self.update_quality_for_road(p);
            p = self.world.next(p, dir);
            self.clear_for_road(p);
        }
        let (Some(first), Some(last)) = (self.flag_at(start), self.flag_at(end)) else {
            return Err(Refused::NothingThere);
        };
        let kind = if boats { RoadKind::Water } else { RoadKind::Normal };
        let road = self.new_road(kind, [first, last], route.to_vec());
        self.new_road_connection(player, road);
        self.note(Note::RoadBuilt { player, at: start, dir: route[0] });

        if self.settings.options.auto_flags && !boats && self.player(player).control == Control::Human {
            let mut p = start;
            for &dir in route {
                p = self.world.next(p, dir);
                if !self.flag_next_to(p) {
                    // Where no flag fits there is none; that is all right.
                    let _ = self.set_flag(player, p);
                }
            }
        }
        Ok(())
    }

    /// Checks a road and puts up the flag at its end.
    fn check_road(&mut self, player: u8, start: Pt, route: &[Dir], boats: bool) -> Result<(), Refused> {
        // Longer than any sensible road, there and back again; keeps nonsense from the network small.
        const LONGEST: usize = 2000;
        let longest = LONGEST.max(2 * (usize::from(self.world.size().w) + usize::from(self.world.size().h)));
        if route.len() < 2 || route.len() > longest {
            return Err(Refused::Route);
        }
        let limit = usize::from(self.settings.options.waterway_length);
        if boats && limit != 0 && route.len() > limit {
            return Err(Refused::Route);
        }
        self.own_flag(player, start)?;
        let mut p = start;
        for &dir in &route[..route.len() - 1] {
            p = self.world.next(p, dir);
            if !self.world.inside_territory(p, Some(player + 1)) || !self.road_possible(p, boats) {
                let there = self.road_exists(start, route);
                return Err(if there { Refused::Exists } else { Refused::Route });
            }
        }
        // The nodes are checked against the map only, not against each other.
        let mut nodes = vec![start];
        for &dir in route {
            let next = self.world.next(nodes[nodes.len() - 1], dir);
            if nodes.contains(&next) {
                return Err(Refused::Route);
            }
            nodes.push(next);
        }
        let end = nodes[nodes.len() - 1];
        if self.flag_at(end).is_some() {
            self.own_flag(player, end).map(|_| ())
        } else {
            self.set_flag(player, end)
        }
    }

    /// Is there a road along the whole route already?
    fn road_exists(&self, start: Pt, route: &[Dir]) -> bool {
        let mut p = start;
        route[..route.len() - 1].iter().all(|&dir| {
            let road = self.world.road(p, dir) != RoadLook::None;
            p = self.world.next(p, dir);
            road
        })
    }

    /// Small decorations give way to a road.
    fn clear_for_road(&mut self, p: Pt) {
        if let Some(id) = self.object_at(p)
            && let Kind::Decoration(d) = &self.get(id).kind
            && d.size == 0
        {
            self.destroy_at(p);
        }
    }

    pub fn destroy_road(&mut self, player: u8, flag: Pt, dir: Dir) -> Result<(), Refused> {
        let flag = self.own_flag(player, flag)?;
        if self.node(flag).routes[dir as usize].is_none() {
            return Err(Refused::NothingThere);
        }
        // The path to the door goes with the building.
        if dir == Dir::NW && self.node_at(self.world.next(self.pos(flag), dir)).is_some_and(|n| !self.is_flag(n)) {
            return Err(Refused::NothingThere);
        }
        self.destroy_road_from(flag, dir);
        Ok(())
    }

    /// Orders a donkey road (option `manual_donkey_roads`).
    pub fn order_donkey_road(&mut self, player: u8, flag: Pt, dir: Dir) -> Result<(), Refused> {
        if !self.settings.options.manual_donkey_roads {
            return Err(Refused::Forbidden);
        }
        let flag = self.own_flag(player, flag)?;
        let road = self.node(flag).routes[dir as usize].ok_or(Refused::NothingThere)?;
        if self.road(road).kind != RoadKind::Normal || !self.is_flag(self.other_end(road, flag)) {
            return Err(Refused::Exists);
        }
        self.upgrade_road(road);
        Ok(())
    }

    /// Everything a player owns burns down. Without a player: everybody's.
    pub(crate) fn destroy_everything(&mut self, player: Option<u8>) {
        for i in 0..self.world.size().count() {
            let p = self.world.size().point(i);
            if let Some(flag) = self.flag_at(p)
                && player.is_none_or(|player| self.node(flag).player == player)
            {
                self.destroy_attached_building(flag);
                self.destroy_at(p);
            }
        }
    }
}
