// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Who owns which land, and the border stones.
//!
//! Every occupied military building claims the nodes around it; where two reach the same
//! node, the nearer one gets it. After a change only the surroundings of the building are
//! worked out again, and whatever stands on lost land is destroyed.
//!
//! Land that a player of another game holds ([`guests`](crate::guests)) is his by the rules
//! there; nobody here can claim it as long as he has it.

use crate::State;
use crate::arena::ObjId;
use crate::data::{BuildingType, Quality};
use crate::first::{CERTAIN, influence};
use crate::geometry::{Dir, Pt, Size};
use crate::ground::{Foreign, Ground};
use crate::notes::{Message, Note};
use crate::object::Kind;
use crate::settings::Pace;
use crate::statistics::Stat;

/// Why the land has to be shared out again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Built,
    Destroyed,
    Captured,
}

/// A part of the map with the owners as they will be.
struct Region {
    map: Size,
    /// First node, counted beyond the edges of the map.
    x: i32,
    y: i32,
    size: Size,
    owner: Vec<u8>,
    /// Distance of the owner's building, and since when he has it (see [`Region::claim`]).
    distance: Vec<(u32, u32)>,
}

impl Region {
    fn new(map: Size, center: Pt, radius: u32) -> Self {
        let rx = (radius as i32).min(i32::from(map.w / 2));
        let ry = (radius as i32).min(i32::from(map.h / 2));
        let size = Size::new((2 * rx as u16 + 1).min(map.w), (2 * ry as u16 + 1).min(map.h));
        Self {
            map,
            x: i32::from(center.x) - rx,
            y: i32::from(center.y) - ry,
            size,
            owner: vec![0; size.count()],
            distance: vec![(0, 0); size.count()],
        }
    }

    fn index(&self, p: Pt) -> Option<usize> {
        let (px, py) = (i32::from(p.x), i32::from(p.y));
        let y = (py - self.y).rem_euclid(i32::from(self.map.h)) as u16;
        // The world of the node that lies in the region: a leaning one is moved to the side.
        let round = (self.y + i32::from(y) - py) / i32::from(self.map.h);
        let x = px - round * i32::from(self.map.shift) - self.x;
        let x = x.rem_euclid(i32::from(self.map.w)) as u16;
        (x < self.size.w && y < self.size.h).then(|| self.size.index(Pt::new(x, y)))
    }

    /// All nodes, row by row.
    fn points(&self) -> impl Iterator<Item = (usize, Pt)> + use<> {
        let (map, x0, y0, size) = (self.map, self.x, self.y, self.size);
        size.points().enumerate().map(move |(i, p)| (i, map.wrap(x0 + i32::from(p.x), y0 + i32::from(p.y))))
    }

    /// The nearest building has a node. Of two at the same distance it is the one that was
    /// manned first (the second number, if the rules ask for it), then that of the owner so far
    /// (`now`), else of the lower number: the later one takes nothing away.
    fn claim(&mut self, p: Pt, owner: u8, distance: (u32, u32), now: u8) {
        let Some(i) = self.index(p) else { return };
        let order = |distance: (u32, u32), owner: u8| (distance, owner != now, owner);
        if self.owner[i] == 0 || order(distance, owner) < order(self.distance[i], self.owner[i]) {
            self.owner[i] = owner;
            self.distance[i] = distance;
        }
    }
}

impl State {
    /// How far a building's land reaches, 0 for none (also while a military building has
    /// not been occupied yet).
    pub fn land_radius(&self, id: ObjId) -> u32 {
        if self.is_guest(self.node(id).player) {
            return 0;
        }
        match &self.get(id).kind {
            Kind::Building(building) if building.holds_land() => self.house(id).territory,
            Kind::Site(site) if site.typ == BuildingType::HarborBuilding => self.numbers.house(site.typ).territory,
            _ => 0,
        }
    }

    fn owner_in(&self, region: &Region, p: Pt) -> u8 {
        match region.index(p) {
            Some(i) => region.owner[i],
            None => self.world.owner(p),
        }
    }

    /// Would all neighbours (but the one in direction `except`) belong to `owner`?
    fn inside_in(&self, region: &Region, p: Pt, owner: u8, except: Dir) -> bool {
        Dir::ALL.iter().all(|&d| d == except || self.owner_in(region, self.world.next(p, d)) == owner)
    }

    fn new_region(&self, building: ObjId, radius: u32, reason: Reason) -> Region {
        let center = self.pos(building);
        let mut region = Region::new(self.world.size(), center, radius);
        let gone = (reason == Reason::Destroyed).then_some(building);
        self.claim_land(&mut region, self.world.military_near(center, 3), gone);
        if self.settings.options.no_allied_push {
            self.leave_to(&mut region, reason, building, |s, old, new| s.is_ally(old, new));
        }
        if self.is_peace() && self.settings.options.peace != u16::MAX {
            self.leave_to(&mut region, reason, building, |_, _, _| true);
        }
        self.clean_region(&mut region);
        region
    }

    /// Shares out the land of a region among the `holders`.
    fn claim_land(&self, region: &mut Region, holders: Vec<ObjId>, gone: Option<ObjId>) {
        let map = self.world.size();
        let holders = holders.into_iter().chain(self.harbor_sites_from_sea.iter().copied());
        if self.settings.options.influence {
            self.claim_by_influence(region, holders, gone);
            return;
        }
        for id in holders {
            let radius = self.land_radius(id);
            if gone == Some(id) || radius == 0 {
                continue;
            }
            let (pos, owner) = (self.pos(id), self.node(id).player + 1);
            // In the original game land ends at the edge of the map.
            let original = self.world_pace() == Pace::Original;
            let since = match &self.get(id).kind {
                Kind::Building(building) if original => building.holds_since,
                _ => 0,
            };
            region.claim(pos, owner, (0, since), self.world.owner(pos));
            for (p, distance) in map.rings(pos, radius) {
                if !original || map.on_one_sheet(pos, p, distance) {
                    region.claim(p, owner, (distance, since), self.world.owner(p));
                }
            }
        }
        for (i, p) in region.points() {
            let foreign = self.world.land.foreign_owner(p);
            if foreign.held {
                region.owner[i] = foreign.owner;
            }
        }
    }

    /// The rule of the first game: every house gives its owner points for the land around it,
    /// and the party with most points has a node, the lower number when it is a draw.
    fn claim_by_influence(&self, region: &mut Region, holders: impl Iterator<Item = ObjId>, gone: Option<ObjId>) {
        let map = self.world.size();
        let count = self.players.len();
        let mut points = vec![0u8; count * region.owner.len()];
        for id in holders {
            let reach = self.land_radius(id);
            let Kind::Building(building) = &self.get(id).kind else { continue };
            if gone == Some(id) || reach == 0 {
                continue;
            }
            let (pos, player, typ) = (self.pos(id), usize::from(self.node(id).player), building.typ);
            for (p, distance) in std::iter::once((pos, 0)).chain(map.rings(pos, reach)) {
                let Some(i) = region.index(p) else { continue };
                // (with a changed reach the same points lie closer or farther)
                let more = influence(typ, if reach == 8 { distance } else { (distance * 8).div_ceil(reach) });
                let sum = &mut points[i * count + player];
                if more == CERTAIN || *sum == CERTAIN {
                    *sum = CERTAIN;
                } else {
                    *sum = (*sum + more).min(CERTAIN - 1);
                }
            }
        }
        for (i, points) in points.chunks_exact(count).enumerate() {
            let most = points.iter().copied().max().unwrap_or(0);
            region.owner[i] = match points.iter().position(|&n| n == most && n > 0) {
                Some(player) => player as u8 + 1,
                None => 0,
            };
        }
    }

    /// The option `no_allied_push`, and with everybody the peace at the beginning.
    fn leave_to(&self, region: &mut Region, reason: Reason, trigger: ObjId, spares: impl Fn(&Self, u8, u8) -> bool) {
        let world = &self.world;
        let is_hq = matches!(&self.get(trigger).kind,
            Kind::Building(b) if b.typ == BuildingType::Headquarters);
        let pos = self.pos(trigger);
        let owner_after = self.owner_in(region, pos);
        let owner_before = if is_hq && reason == Reason::Built { owner_after } else { world.owner(pos) };
        for (i, p) in region.points() {
            let (old, new) = (world.owner(p), region.owner[i]);
            if old == new || self.owned_by_guest(old) || self.owned_by_guest(new) {
                continue;
            }
            let allied = old > 0 && new > 0 && spares(self, old - 1, new - 1);
            // Land of an ally is only taken over when he loses a building; nobody gains
            // by losing a building, and nobody loses by gaining one.
            if (allied && (owner_before != old || reason == Reason::Built) && !is_hq)
                || (owner_before == new && reason != Reason::Built)
                || (owner_before == old && old > 0 && reason == Reason::Built)
                || (owner_after == old && reason == Reason::Captured)
            {
                region.owner[i] = old;
            }
        }
    }

    /// Owners count from 1, 0 is nobody.
    fn owned_by_guest(&self, owner: u8) -> bool {
        owner != 0 && self.is_guest(owner - 1)
    }

    /// Points without inner land next to them would only be loose border stones.
    fn clean_region(&self, region: &mut Region) {
        let world = &self.world;
        for (i, p) in region.points() {
            let owner = region.owner[i];
            if owner == 0 || self.owned_by_guest(owner) {
                continue;
            }
            let near = Dir::ALL.map(|d| (d, world.next(p, d)));
            if near.iter().any(|&(d, n)| {
                self.owner_in(region, n) == owner && self.inside_in(region, n, owner, d.opposite())
            }) {
                continue;
            }
            let heir = near.iter().find_map(|&(d, n)| {
                let other = self.owner_in(region, n);
                (other != 0
                    && other != owner
                    && !self.owned_by_guest(other)
                    && self.inside_in(region, n, other, d.opposite()))
                .then_some(other)
            });
            region.owner[i] = heir.unwrap_or(0);
        }
        for (i, p) in region.points() {
            if region.owner[i] == 0 {
                region.owner[i] = world.land.foreign_owner(p).owner;
            }
        }
    }

    pub(crate) fn recalc_territory(&mut self, building: ObjId, reason: Reason) {
        /// Reaches a little further, for border stones and odd rests of land.
        const MARGIN: u32 = 2;
        let radius = match &self.get(building).kind {
            Kind::Building(b) => self.numbers.house(b.typ).territory,
            Kind::Site(s) => self.numbers.house(s.typ).territory,
            _ => return,
        };
        let pos = self.pos(building);
        let player = self.node(building).player;
        let region = self.new_region(building, radius + MARGIN, reason);
        let lost = (reason == Reason::Built).then_some(pos);
        let sight = self.military_sight(radius);
        self.share_out(&region, Some(building), lost, |state| {
            if reason == Reason::Destroyed {
                state.recalc_visibility_around(pos, sight, player, Some(building));
            } else {
                state.make_visible_around(pos, sight, player);
            }
        });
    }

    /// Gives the land of a region to its new owners, with everything that follows from it.
    /// `trigger` is the building it happens for. Who loses land because of a new building at
    /// `lost` is told. `look` brings up to date what can be seen, before there is any news.
    fn share_out(&mut self, region: &Region, trigger: Option<ObjId>, lost: Option<Pt>, look: impl FnOnce(&mut Self)) {
        let mut changed = Vec::new();
        let mut growth = vec![0i32; self.players.len()];
        for (i, p) in region.points() {
            let (old, new) = (self.world.owner(p), region.owner[i]);
            if old == new {
                continue;
            }
            self.world.set_owner(p, new);
            changed.push(p);
            if new != 0 {
                growth[usize::from(new) - 1] += 1;
            }
            if old != 0 {
                growth[usize::from(old) - 1] -= 1;
            }
        }
        let affected = self.world.size().with_neighbours(&changed);
        for &p in &affected {
            self.destroy_rests(p, self.world.owner(p), trigger);
        }
        // Roads that only pass through.
        for &p in &affected {
            if self.world.object(p).is_some() {
                continue;
            }
            let Some((flag, dir)) = self.road_flag(p, None) else { continue };
            let owner = self.world.owner(p);
            if self.node(flag).player + 1 == owner && self.world.inside_territory(p, Some(owner)) {
                continue;
            }
            self.destroy_road_from(flag, dir);
        }
        for &p in &affected {
            self.update_quality(p);
            // The building above, in case this could be its flag.
            let above = self.world.next(p, Dir::NW);
            if self.world.quality[self.world.index(above)] != Quality::Nothing {
                self.update_quality(above);
            }
        }
        self.recalc_border_stones(region);
        look(self);
        for (i, &change) in growth.iter().enumerate() {
            self.change_stat(i as u8, Stat::Country, change);
            if let Some(pos) = lost
                && change < 0
            {
                self.note(Note::Message { player: i as u8, message: Message::LostLand, at: Some(pos) });
            }
        }
        if !changed.is_empty() {
            self.mission_land_changed(&changed);
            self.note(Note::LandChanged { nodes: changed });
        }
    }

    /// Land of players of another game has changed hands. What becomes free goes to buildings
    /// here that reach it.
    pub fn set_foreign_land(&mut self, changes: &[(Pt, Foreign)]) {
        const MARGIN: i32 = 2;
        let Some(&(first, _)) = changes.first() else { return };
        let (mut low, mut high) = (first, first);
        for &(p, owner) in changes {
            low = Pt::new(low.x.min(p.x), low.y.min(p.y));
            high = Pt::new(high.x.max(p.x), high.y.max(p.y));
            let crate::ground::Land::S2(land) = &mut self.world.land;
            land.set_foreign_owner(p, owner);
        }
        let map = self.world.size();
        let span = |low: u16, high: u16, whole: u16| (high - low + 1 + 2 * MARGIN as u16).min(whole);
        let size = Size::new(span(low.x, high.x, map.w), span(low.y, high.y, map.h));
        let mut region = Region {
            map,
            x: i32::from(low.x) - MARGIN,
            y: i32::from(low.y) - MARGIN,
            size,
            owner: vec![0; size.count()],
            distance: vec![(0, 0); size.count()],
        };
        let mut holders: Vec<ObjId> =
            self.players.iter().flat_map(|p| p.military.iter().chain(&p.warehouses).copied()).collect();
        holders.sort_unstable_by(|a, b| b.cmp(a));
        self.claim_land(&mut region, holders, None);
        self.clean_region(&mut region);
        self.share_out(&region, None, None, |_| {});
    }

    /// Would pulling this building down change the owner of land one can walk on?
    pub fn destruction_changes_land(&self, building: ObjId) -> bool {
        let radius = self.land_radius(building);
        let region = self.new_region(building, radius, Reason::Destroyed);
        let land = &self.world.land;
        region.points().any(|(i, p)| {
            self.world.owner(p) != region.owner[i]
                && ((land.below(p).walkable() && land.lower_right(p).walkable())
                    || self
                        .world
                        .size()
                        .neighbours(p)
                        .iter()
                        .any(|&n| land.below(n).walkable() || land.lower_right(n).walkable()))
        })
    }

    #[cfg(test)]
    pub(crate) fn recalc_all_border_stones(&mut self) {
        let size = self.world.size();
        self.recalc_border_stones(&Region { map: size, x: 0, y: 0, size, owner: Vec::new(), distance: Vec::new() });
    }

    fn recalc_border_stones(&mut self, region: &Region) {
        let map = self.world.size();
        let grow = |start: i32, part: u16, whole: u16| {
            let extra = 3.min((whole - part).div_ceil(2));
            (start - i32::from(extra), (part + 2 * extra).min(whole))
        };
        let (x0, w) = grow(region.x, region.size.w, map.w);
        let (y0, h) = grow(region.y, region.size.h, map.h);
        for y in 0..h {
            for x in 0..w {
                let p = map.wrap(x0 + i32::from(x), y0 + i32::from(y));
                let owner = self.world.owner(p);
                let mut stones = [0; 4];
                if owner != 0 && self.world.is_border(p, owner) {
                    stones[0] = owner;
                    for (stone, dir) in stones[1..].iter_mut().zip([Dir::E, Dir::SE, Dir::SW]) {
                        if self.world.is_border(self.world.next(p, dir), owner) {
                            *stone = owner;
                        }
                    }
                }
                let i = self.world.index(p);
                self.world.stones[i] = stones;
            }
        }
    }

    /// Destroys what a player has built on land he lost.
    fn destroy_rests(&mut self, p: Pt, owner: u8, except: Option<ObjId>) {
        let Some(id) = self.node_at(p) else { return };
        if Some(id) == except || (self.node(id).player + 1 == owner && !self.world.is_border(p, owner)) {
            return;
        }
        // Buildings that hold land themselves stay. Usually they stand on their player's
        // land, but not always (allies, colonies).
        let is_flag = self.is_flag(id);
        let building = if is_flag { self.object_at(self.world.next(p, Dir::NW)) } else { Some(id) };
        if let Some(building) = building {
            let holds = match &self.get(building).kind {
                Kind::Building(b) => b.holds_land(),
                Kind::Site(_) => self.harbor_sites_from_sea.contains(&building),
                _ => false,
            };
            if holds {
                return;
            }
        }
        let place = except.filter(|&e| self.exists(e)).map(|e| self.flag_place(e));
        if is_flag && (except.is_none() || place.is_some_and(|place| p != place)) {
            self.destroy_attached_building(id);
        }
        self.destroy_at(p);
    }
}
