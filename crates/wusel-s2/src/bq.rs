// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What can be built where.

use crate::State;
use crate::data::Quality;
use crate::geometry::{Dir, Pt};
use crate::ground::{Ground, Use};
use crate::object::Blocking;

impl State {
    /// How whatever stands on a node gets in the way.
    pub fn blocking(&self, p: Pt) -> Blocking {
        match self.world.object(p).and_then(|id| self.obj(id)) {
            Some(object) => object.blocking(),
            None => self.world.land.obstacle(p),
        }
    }

    pub fn flag_next_to(&self, p: Pt) -> bool {
        self.world.size().neighbours(p).iter().any(|&n| self.blocking(n) == Blocking::Flag)
    }

    /// What a player can build on a node now.
    pub fn quality(&self, p: Pt, player: u8) -> Quality {
        let quality = self.world.quality[self.world.index(p)];
        if quality == Quality::Nothing || !self.world.inside_territory(p, Some(player + 1)) {
            return Quality::Nothing;
        }
        // With the flag of the building on the border there is room for a flag only.
        if quality != Quality::Flag && !self.world.inside_territory(self.world.next(p, Dir::SE), None) {
            let near = [Dir::W, Dir::NW, Dir::NE];
            if near.iter().any(|&d| self.blocking(self.world.next(p, d)) == Blocking::Flag) {
                return Quality::Nothing;
            }
            return Quality::Flag;
        }
        quality
    }

    pub(crate) fn update_quality(&mut self, p: Pt) {
        let quality = self.calc_quality(p);
        let i = self.world.index(p);
        self.world.quality[i] = quality;
    }

    /// After a change of the node: it and everything up to two steps away.
    pub(crate) fn update_quality_around(&mut self, p: Pt) {
        self.update_quality(p);
        for q in self.world.size().around(p, 2) {
            self.update_quality(q);
        }
    }

    /// After a new or removed piece of road.
    pub(crate) fn update_quality_for_road(&mut self, p: Pt) {
        self.update_quality(p);
        for dir in [Dir::E, Dir::SE, Dir::SW] {
            self.update_quality(self.world.next(p, dir));
        }
    }

    fn flag_quality(&self, p: Pt) -> Quality {
        if self.blocking(p) != Blocking::None {
            return Quality::Nothing;
        }
        let mut possible = false;
        for surface in self.world.around(p) {
            match surface.allows {
                Use::Danger => return Quality::Nothing,
                Use::Build | Use::Uneven | Use::Mine | Use::Walk => possible = true,
                Use::Sail | Use::Nothing => {}
            }
        }
        let near = self.world.size().neighbours(p).map(|n| self.blocking(n));
        if !possible || near.contains(&Blocking::NothingAround) || near.contains(&Blocking::Flag) {
            return Quality::Nothing;
        }
        Quality::Flag
    }

    /// What the land, the objects and the roads allow, without regard to territory.
    pub fn calc_quality(&self, p: Pt) -> Quality {
        const LARGE: [Dir; 3] = [Dir::W, Dir::NW, Dir::NE];
        if self.blocking(p) != Blocking::None {
            return Quality::Nothing;
        }
        let world = &self.world;
        let (mut build, mut uneven, mut mine, mut walk) = (0, 0, 0, 0);
        for surface in world.around(p) {
            match surface.allows {
                Use::Build => build += 1,
                Use::Uneven => uneven += 1,
                Use::Mine => mine += 1,
                Use::Walk => walk += 1,
                Use::Danger => return Quality::Nothing,
                Use::Sail | Use::Nothing => {}
            }
        }
        let mut quality = if mine == 6 {
            Quality::Mine
        } else if build == 6 {
            Quality::Castle
        } else if uneven > 0 && build + uneven == 6 {
            Quality::Hut
        } else if world.land.steep() && mine > 0 && build + uneven + mine == 6 {
            Quality::Mine
        } else if build + uneven + mine + walk > 0 {
            Quality::Flag
        } else {
            return Quality::Nothing;
        };

        let around = world.size().neighbours(p);
        let height = world.height(p);
        let flag_height = world.height(around[Dir::SE as usize]);
        if world.land.steep() {
            if matches!(quality, Quality::Castle | Quality::Hut) {
                quality = self.steep_quality(p, quality == Quality::Castle);
            }
        } else if quality == Quality::Castle {
            if flag_height > height.saturating_add(1) || around.iter().any(|&n| world.height(n).abs_diff(height) > 3) {
                quality = Quality::Flag;
            } else if (0..12).any(|i| world.height(world.size().neighbour2(p, i)).abs_diff(height) > 2) {
                quality = Quality::Hut;
            }
        } else if quality == Quality::Mine && flag_height > height.saturating_add(3) {
            quality = Quality::Flag;
        }

        let near = around.map(|n| self.blocking(n));
        // A large house leaves the dead trees and rocks beside it standing (as in the original
        // game), one of the first game clears trees away.
        let in_the_way = |d: Dir| match near[d as usize] {
            Blocking::None => false,
            Blocking::Tree => !world.land.steep(),
            Blocking::Single => world.land.steep() || self.object_at(around[d as usize]).is_none(),
            _ => true,
        };
        if near.contains(&Blocking::NothingAround)
            || near[Dir::E as usize] == Blocking::Flag
            || near[Dir::SW as usize] == Blocking::Flag
        {
            return Quality::Nothing;
        }
        if near.contains(&Blocking::FlagsAround) {
            quality = Quality::Flag;
        } else if quality > Quality::Hut && near.contains(&Blocking::Tree) && !world.land.steep() {
            quality = Quality::Hut;
        } else if quality == Quality::Castle && LARGE.into_iter().any(in_the_way) {
            quality = Quality::House;
        }
        // A castle next to a house is not possible, the other way round it is; the original
        // game has it like this too.
        if quality == Quality::Castle
            && (!world.land.steep() && (0..12).any(|i| self.blocking(world.size().neighbour2(p, i)) == Blocking::Building)
                || LARGE.iter().any(|&d| world.on_road(around[d as usize])))
        {
            quality = Quality::House;
        }
        if quality == Quality::Flag || world.on_road(p) {
            return if near.contains(&Blocking::Flag) { Quality::Nothing } else { Quality::Flag };
        }
        if quality == Quality::Castle && world.seas.harbor_at(world.index(p)).is_some() {
            quality = Quality::Harbor;
        }
        // The building needs its flag.
        if near[Dir::SE as usize] == Blocking::Flag
            || self.flag_quality(around[Dir::SE as usize]) != Quality::Nothing
        {
            return quality;
        }
        if near.contains(&Blocking::Flag) { Quality::Nothing } else { Quality::Flag }
    }

    /// Can a road pass here (start and end are checked elsewhere)?
    pub fn road_possible(&self, p: Pt, boats: bool) -> bool {
        let world = &self.world;
        if self.blocking(p) != Blocking::None || world.stones(p)[0] != 0 {
            return false;
        }
        for dir in Dir::ALL {
            if self.blocking(world.next(p, dir)) == Blocking::NothingAround
                || world.road(p, dir) != crate::world::RoadLook::None
            {
                return false;
            }
        }
        if boats {
            return world.is_water(p);
        }
        world.reachable(p)
    }
}
