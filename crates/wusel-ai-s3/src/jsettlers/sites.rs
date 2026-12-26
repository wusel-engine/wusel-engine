// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Where to put a building (the `…ConstructionPositionFinder`s).
//!
//! Every place of the own land gets a number, and the lowest wins. Most places are ruled out
//! before anything slow is asked: by the room there is around them, and by the part of their
//! number that is known without looking at the ground.

use super::Fixes;
use super::home::{Census, Home};
use super::iron;
use super::world::{Thing, World};
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use wusel_ai::s3::raster::FAR;
use wusel_ai::s3::{Area, Raster, View};
use wusel_s3::building::mine;
use wusel_s3::data::{self, BuildingData};
use wusel_s3::geo::{Dir, Pos};
use wusel_s3::ground::{Crop, Ground};
use wusel_s3::kinds::{BuildingKind, MovableKind, People, Resource};

/// Wine that has to grow for each temple.
const VINES_PER_TEMPLE: u32 = 15;
/// Tiles with fish a fisher can live from.
const ENOUGH_FISH: u32 = 40;
/// Tiles for corn that are worth another farm.
const ENOUGH_FIELDS: u32 = 30;
/// Trees a lumberjack has enough to do with.
const ENOUGH_TREES: u32 = 30;

pub struct Finder<'a> {
    pub v: View<'a>,
    pub home: &'a Home,
    pub census: &'a Census<'a>,
    pub world: &'a World,
    pub fixes: &'a Fixes,
}

/// How places are rated.
struct Rule<'r> {
    /// The lower the better; `None`: not here.
    rate: Box<dyn Fn(Pos) -> Option<i32> + 'r>,
    /// Adds what there is to dig.
    effort: bool,
    /// Adds this if it takes away fields of a farm; `None`: never there.
    on_fields: Option<i32>,
    /// Looks only at every so many tiles in each direction.
    step: i32,
    /// Only here, not on all of the own land.
    within: Option<Area>,
}

impl<'r> Rule<'r> {
    fn new(rate: impl Fn(Pos) -> Option<i32> + 'r) -> Self {
        Self { rate: Box::new(rate), effort: false, on_fields: None, step: 1, within: None }
    }
}

/// The biggest hexagon in the area of a building: its middle and radius. Around it there must
/// be room.
fn heart(data: &BuildingData) -> ((i32, i32), i32) {
    let is_in = |x: i32, y: i32, radius: i32| {
        let mut all = (-radius..=radius).flat_map(|dy| (-radius..=radius).map(move |dx| (dx, dy)));
        all.all(|(dx, dy)| (dx - dy).abs() > radius || data.area.contains(&(x + dx, y + dy)))
    };
    let radius = |&(x, y): &(i32, i32)| (0..).take_while(|&r| is_in(x, y, r)).last().unwrap_or(0);
    let best = data.area.iter().map(|o| (radius(o), *o)).max_by_key(|&(r, _)| r);
    best.map_or(((0, 0), 0), |(r, o)| (o, r))
}

impl Finder<'_> {
    /// The best place for a building; `None`: there is none now.
    pub fn find(&self, kind: BuildingKind) -> Option<Pos> {
        use BuildingKind::*;
        let data = data::building(self.v.people(), kind)?;
        let radius = self.v.numbers().house(kind).radius;
        let steps = |raster: Raster| move |p: Pos| raster.get(p).filter(|&d| d != FAR).map(i32::from);
        let near = |raster: Raster| {
            let steps = steps(raster);
            move |p: Pos| steps(p).filter(|&d| d < radius)
        };
        let malus = if self.fixes.keep_work_areas { 30 } else { 12 };
        match kind {
            Stonecutter => {
                let stones = near(self.steps_to(self.home.stones.iter()));
                let others = self.places_of(kind);
                let is_other = move |p: Pos| others.iter().any(|b| b.distance(p) <= radius);
                let rate = move |p| Some(stones(p)? + if is_other(p) { 8 } else { 0 });
                self.best(data, Rule { on_fields: Some(malus), ..Rule::new(rate) })
            }
            Lumberjack if self.fixes.quick_start => {
                let trees = Raster::counted_places(self.home.room.area, self.home.trees.iter());
                let others = self.places_of(Lumberjack);
                let rate = |p: Pos| {
                    let count = trees.count_in_circle(p.plus(data.work_center), radius).min(ENOUGH_TREES) as i32;
                    let near = others.iter().filter(|other| other.distance(p) <= radius).count() as i32;
                    let view = if self.is_south_free(p) { 0 } else { 2 };
                    (count > 0).then_some(ENOUGH_TREES as i32 / 2 * near + view - count)
                };
                self.best(data, Rule { on_fields: Some(malus), step: 2, ..Rule::new(rate) })
            }
            Lumberjack => {
                let trees = near(self.steps_to(self.home.trees.iter()));
                let rate = move |p| Some(trees(p)? + if self.is_south_free(p) { 0 } else { 8 });
                self.best(data, Rule { on_fields: Some(malus), ..Rule::new(rate) })
            }
            Forester => {
                let [lumberjacks, foresters] = [Lumberjack, Forester].map(|kind| self.places_of(kind));
                let rate = |p| Some(to_nearest(&lumberjacks, p) - to_nearest(&foresters, p));
                self.best(data, Rule::new(rate))
            }
            Tower | BigTower | Castle => self.find_tower(data, malus),
            Farm => self.find_fields(data, Crop::Corn, radius),
            Winegrower => self.find_fields(data, Crop::Wine, radius),
            RiceFarm => self.find_fields(data, Crop::Rice, radius),
            Beekeeping => self.find_fields(data, Crop::Hive, radius),
            AgaveFarm => self.find_fields(data, Crop::Agave, radius),
            SunflowerFarm => self.find_fields(data, Crop::Sunflower, radius),
            CoalMine | IronMine | GoldMine | GemsMine | SulfurMine | StoneMine => {
                let (resource, _) = kind.mined()?;
                let least = if self.fixes.clear_used_up { 40 } else { 1 };
                // hardly anything ever gets to a mine at the other end of the land
                let way = |p: Pos| match p.distance(self.census.center) {
                    distance if self.fixes.measured_building => 2 * distance,
                    distance => distance / 100,
                };
                let rate = |p: Pos| {
                    let amount = self.ore_below(data, p, resource);
                    (amount >= least).then(|| way(p) - amount)
                };
                self.best(data, Rule { on_fields: Some(0), ..Rule::new(rate) })
            }
            Waterworks => {
                let rivers = near(self.steps_to(self.home.rivers.iter()));
                self.best(data, Rule::new(rivers))
            }
            Fisher if self.fixes.clear_used_up => {
                let others = self.places_of(Fisher);
                let fish = Raster::counted_places(self.home.room.area, self.home.fish.iter());
                let rate = |p: Pos| {
                    let count = fish.count_in_circle(p.plus(data.work_center), radius).min(ENOUGH_FISH) as i32;
                    let is_taken = others.iter().any(|other| other.distance(p) <= radius);
                    (count > 0).then(|| if is_taken { ENOUGH_FISH as i32 } else { 0 } - count)
                };
                self.best(data, Rule { step: 2, ..Rule::new(rate) })
            }
            Fisher => {
                let fish = near(self.steps_to(self.home.fish.iter()));
                self.best(data, Rule::new(fish))
            }
            BigTemple if self.census.all[Temple] == 0 => None,
            Temple if !self.is_enough_wine() => None,
            _ => match neighbour(self.v.people(), kind) {
                Some(needed) => self.find_near(data, &self.places_of(needed)),
                None => {
                    let movables = self.v.state().movables.iter();
                    let is_digger = |kind, player| kind == MovableKind::Digger && player == self.v.me();
                    let diggers: Vec<Pos> = movables.filter(|m| is_digger(m.kind, m.player)).map(|m| m.pos).collect();
                    self.find_near(data, &diggers)
                }
            },
        }
    }

    /// Neither bakers nor pigs can do without: there is a waterworks, or a place for one.
    pub fn has_water(&self) -> bool {
        use BuildingKind::Waterworks;
        let has_place = || !self.fixes.finds_water || self.find(Waterworks).is_some();
        self.census.all[Waterworks] > 0 || !self.home.rivers.is_empty() && has_place()
    }

    /// For a tower against somebody close to the border.
    pub fn find_guard(&self, threatened: &[Pos]) -> Option<Pos> {
        let data = data::building(self.v.people(), BuildingKind::Tower)?;
        let radius = self.v.numbers().house(BuildingKind::Tower).territory;
        threatened.iter().find_map(|&border| {
            let rate = |p: Pos| Some(p.distance(border)).filter(|&d| d < radius);
            let within = Some(Area::around(border, radius, self.v.size()));
            self.best(data, Rule { within, ..Rule::new(rate) })
        })
    }

    /// The place nearest to another one, closer to it than `reach`.
    pub fn find_towards(&self, kind: BuildingKind, target: Pos, reach: i32) -> Option<Pos> {
        /// Farther away nobody sees a tile more or less.
        const FAR_AWAY: i32 = 40;
        let data = data::building(self.v.people(), kind)?;
        let rate = |p: Pos| Some(p.distance(target)).filter(|&d| d < reach);
        let (step, within) = match reach {
            FAR_AWAY.. => (2, None),
            _ => (1, Some(Area::around(target, reach, self.v.size()))),
        };
        self.best(data, Rule { on_fields: Some(30), step, within, ..Rule::new(rate) })
    }

    fn is_enough_wine(&self) -> bool {
        let temples = self.census.all[BuildingKind::Temple] + 1;
        self.v.people().drink_maker() != BuildingKind::Winegrower || self.home.vines >= temples * VINES_PER_TEMPLE
    }

    /// Close to one of these.
    fn find_near(&self, data: &BuildingData, places: &[Pos]) -> Option<Pos> {
        self.best(data, Rule { effort: true, ..Rule::new(|p| Some(to_nearest(places, p))) })
    }

    /// Where most plants can grow.
    fn find_fields(&self, data: &BuildingData, crop: Crop, radius: i32) -> Option<Pos> {
        let land = self.v.land();
        let is_free = |p: Pos| match crop {
            // it grows where nothing is built
            Crop::Rice => self.v.reader().owner(p) == Some(self.v.me()),
            _ => self.home.room.get(p).is_some_and(|room| room > 0),
        };
        let rows = Raster::counted_rows(self.home.room.area, |p| is_free(p) && land.can_plant(p, crop));
        let is_first = crop != Crop::Corn || self.census.all[BuildingKind::Farm] < iron::FIRST_FARMS;
        let least = if is_first || !self.fixes.grows_corn { 1 } else { ENOUGH_FIELDS };
        let rate = |p: Pos| {
            let count = rows.count_in_circle(p.plus(data.work_center), radius);
            (count >= least).then_some(-(count as i32))
        };
        let step = if radius > 6 { 2 } else { 1 };
        self.best(data, Rule { step, ..Rule::new(rate) })
    }

    fn find_tower(&self, data: &BuildingData, malus: i32) -> Option<Pos> {
        let first = self.census.of(BuildingKind::Tower).next();
        if !self.fixes.early_towers {
            let first = first?.pos;
            return self.best(data, Rule { on_fields: Some(0), ..Rule::new(|p| Some(p.distance(first))) });
        }
        // without stones in the land the next tower goes towards the nearest ones
        if self.home.lacks_stones() {
            let stones: Vec<Pos> = self.world.all(Thing::Stone, 4).collect();
            if !stones.is_empty() {
                let rate = |p: Pos| Some(to_nearest(&stones, p));
                return self.best(data, Rule { on_fields: Some(malus), step: 2, ..Rule::new(rate) });
            }
        }
        // where most land can be won, above all land with what is missing
        let need = |resource: Resource| if self.home.riches.ore[resource.index()] < 100 { 12 } else { 2 };
        let things = [
            (Thing::Coal, need(Resource::Coal)),
            (Thing::Iron, need(Resource::IronOre)),
            (Thing::Hope, need(Resource::Coal).max(need(Resource::IronOre))),
            (Thing::Gold, 2),
            (Thing::Stone, if self.home.stones.len() < 20 { 6 } else { 1 }),
            (Thing::River, if self.has_water() { 0 } else { 10 }),
        ];
        let around = |p: Pos| p.distance(self.census.center) < 150;
        let things: Vec<(Pos, i32)> = things
            .into_iter()
            .flat_map(|(thing, worth)| self.world.all(thing, 4).filter(|&p| around(p)).map(move |p| (p, worth)))
            .collect();
        let (r, land) = (self.v.reader(), self.v.land());
        let radius = self.v.numbers().house(BuildingKind::Tower).territory;
        let rate = |p: Pos| {
            let is_gain = |p: &Pos| self.v.knows(*p) && r.owner(*p).is_none() && !land.landscape(*p).is_blocking();
            let new = Dir::ALL.iter().flat_map(|&d| [9, 15, 21, 26].map(|n| p.steps(d, n))).filter(is_gain).count();
            let near = things.iter().filter(|t| t.0.distance(p) < radius - 6);
            let rare = near.map(|t| t.1).sum::<i32>().min(60);
            (new >= 4).then(|| -(4 * new as i32 + rare))
        };
        self.best(data, Rule { effort: true, on_fields: Some(malus), step: 3, ..Rule::new(rate) })
    }

    /// Units of a resource within reach of a mine, as far as the player knows.
    fn ore_below(&self, data: &BuildingData, p: Pos, resource: Resource) -> i32 {
        let fields = mine::reach(data, p, self.v.numbers()).into_iter();
        let ore = fields.filter_map(|p| self.v.ore(p)).filter(|o| o.0 == resource);
        let amount: u32 = ore.map(|o| u32::from(o.1)).sum();
        (amount * self.v.tiles_per_sign(resource)) as i32
    }

    fn places_of(&self, kind: BuildingKind) -> Vec<Pos> {
        self.census.of(kind).map(|b| b.pos).collect()
    }

    fn steps_to(&self, places: impl Iterator<Item = Pos>) -> Raster {
        Raster::distances(self.home.room.area, places)
    }

    /// The work of a lumberjack is seen best when there is nothing in front of it.
    fn is_south_free(&self, p: Pos) -> bool {
        let mut places = [(0, 12), (5, 12), (10, 12), (0, 6), (5, 6), (10, 6)].into_iter();
        places.all(|o| self.home.room.get(p.plus(o)).is_some_and(|room| room > 2))
    }

    /// Whether somebody lives off the land a building here would cover.
    fn takes_fields(&self, data: &BuildingData, fields: &[(Pos, i32)], p: Pos) -> bool {
        const REACH: i32 = 14;
        let near = fields.iter().filter(|(center, radius)| center.distance(p) < radius + REACH);
        near.into_iter().any(|&(center, radius)| data.blocked_at(p).any(|tile| tile.distance(center) < radius))
    }

    /// The place with the lowest number, the first of those.
    fn best(&self, data: &BuildingData, rule: Rule) -> Option<Pos> {
        use BuildingKind::*;
        let (r, land) = (self.v.reader(), self.v.land());
        let kinds: &[_] = if self.fixes.keep_work_areas {
            &[Farm, Winegrower, RiceFarm, Beekeeping, AgaveFarm, SunflowerFarm]
        } else {
            &[Farm, Winegrower, RiceFarm, AgaveFarm, SunflowerFarm]
        };
        let farms = kinds.iter().flat_map(|&kind| self.census.of(kind));
        let fields: Vec<(Pos, i32)> = farms.map(|b| (b.work_center, self.v.numbers().house_of(b.people, b.kind).radius)).collect();
        // saplings need room, too
        let is_forest = matches!(data.kind, Lumberjack | Forester | Sawmill) || data.mine;
        let foresters: Vec<Pos> = if self.fixes.keep_work_areas && !is_forest {
            self.census.of(Forester).map(|b| b.work_center).collect()
        } else {
            Vec::new()
        };
        let (middle, radius) = heart(data);
        let ground = data.allowed_ground((0, 0));
        let has_room = |p: Pos| {
            let room = self.home.room.get(p.plus(middle)).unwrap_or(0);
            i32::from(room) > radius && ground.contains(&land.landscape(p))
        };
        let is_looked_at = |p: &Pos| i32::from(p.x) % rule.step == 0 && i32::from(p.y) % rule.step == 0;
        // All places by what is known without looking at the ground, which is slow. Then the ground
        // of the best ones, until no other can be better.
        let area = rule.within.unwrap_or(self.home.room.area);
        let places = area.places().enumerate().filter(|(_, p)| is_looked_at(p) && has_room(*p));
        let rated = places.filter_map(|(i, p)| Some(Reverse(((rule.rate)(p)?, i, false))));
        let mut rated: BinaryHeap<_> = rated.collect();
        let mut best: Option<(i32, usize)> = None;
        while let Some(Reverse((score, i, has_malus))) = rated.pop() {
            if best.is_some_and(|b| (score, i) >= b) {
                break;
            }
            let p = area.place(i);
            if !has_malus {
                let mut malus = 0;
                if foresters.iter().any(|f| f.distance(p) < 10) {
                    malus += 6;
                }
                if self.takes_fields(data, &fields, p) {
                    let Some(more) = rule.on_fields else { continue };
                    malus += more;
                }
                if malus > 0 {
                    rated.push(Reverse((score + malus, i, true)));
                    continue;
                }
            }
            let Some(effort) = r.site_effort(self.v.me(), data.kind, p) else { continue };
            let found = (score + if rule.effort { i32::from(effort) } else { 0 }, i);
            best = Some(best.map_or(found, |b| b.min(found)));
        }
        best.map(|b| area.place(b.1))
    }
}

/// How far it is to the nearest one; 0: there is none.
fn to_nearest(places: &[Pos], p: Pos) -> i32 {
    places.iter().map(|place| place.distance(p)).min().unwrap_or(0)
}

/// The building whose goods it needs, or that needs its goods.
fn neighbour(people: People, kind: BuildingKind) -> Option<BuildingKind> {
    use BuildingKind::*;
    Some(match kind {
        Sawmill => Lumberjack,
        IronMelt => IronMine,
        Weaponsmith | Toolsmith => IronMelt,
        Barrack => Weaponsmith,
        Mill | PigFarm => Farm,
        Baker | Brewery => Mill,
        Slaughterhouse => PigFarm,
        GoldMelt => GoldMine,
        Stock => GoldMelt,
        Distillery => RiceFarm,
        MeadBrewery => Beekeeping,
        AgaveDistillery => AgaveFarm,
        OilPress => SunflowerFarm,
        Temple => people.drink_maker(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_a_hexagon_in_every_building() {
        for people in People::ALL {
            for kind in BuildingKind::ALL {
                let Some(data) = data::building(*people, *kind) else { continue };
                let (middle, radius) = heart(data);
                assert!(data.area.contains(&middle) && radius >= 1, "{people:?} {kind:?}: {radius}");
                let tiles = 1 + 3 * radius * (radius + 1);
                assert!(tiles as usize <= data.area.len());
            }
        }
    }
}
