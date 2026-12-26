// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Starting a match: from a map file, or step by step from land made by a program.

use crate::State;
use crate::animals::Species;
use crate::data::Quality;
use crate::geometry::{Dir, MAX_SIZE, Pt, Size};
use crate::ground::{Ground, Land, Resource, ResourceKind, S2Ground};
use crate::nature::{Decoration, Picture};
use crate::numbers::Numbers;
use crate::object::{Blocking, Kind};
use crate::player::Player;
use crate::rng::Rng;
use crate::settings::{Exploration, GoldDeposits, Pace, PlayerSetup, Settings, Water};
use crate::world::World;
use thiserror::Error;
use wusel_formats_s2::map::{Animal, Layer, Map, Object as MapObject, Resource as MapResource};
use wusel_stats::Changes;

/// As many as a byte can tell apart: there is no limit of the rules.
pub const MAX_PLAYERS: usize = wusel_players::MOST;

#[derive(Debug, Error)]
pub enum LoadError {
    #[error("the map cannot be read: {0}")]
    Map(#[from] wusel_formats_s2::Error),
    #[error("a map of {0} × {1} nodes cannot be played (sides from 2 to {MAX_SIZE}, even height)")]
    Size(u16, u16),
    #[error("a match has 1 to {MAX_PLAYERS} players, not {0}")]
    Players(usize),
    #[error("the map has no start position for player {0}")]
    NoStart(usize),
    #[error("this is not the map of the mission")]
    OtherMap,
}

impl State {
    /// A world without objects. After placing what stands there call [`State::start`].
    pub fn new(land: Land, players: &[PlayerSetup], settings: Settings) -> Result<Self, LoadError> {
        let Size { w, h, .. } = land.size();
        if !(2..=MAX_SIZE).contains(&w) || !(2..=MAX_SIZE).contains(&h) || h % 2 != 0 {
            return Err(LoadError::Size(w, h));
        }
        if players.is_empty() || players.len() > MAX_PLAYERS {
            return Err(LoadError::Players(players.len()));
        }
        let visible = settings.exploration == Exploration::Disabled;
        let settings = Settings { options: settings.options.checked(), ..settings };
        let (pace, first_pace) = (settings.options.pace, settings.options.first_pace);
        let mut state = Self {
            rng: Rng::new(settings.seed),
            world: World::new(land, players.len(), visible),
            players: players.iter().map(Player::new).collect(),
            settings,
            events: Default::default(),
            objects: Default::default(),
            harbor_sites_from_sea: Vec::new(),
            decided: false,
            winners: Default::default(),
            mission: None,
            contest: None,
            numbers: Numbers::new(pace, Changes::default()),
            first_numbers: Numbers::first(first_pace, Changes::default()),
            lookouts: Vec::new(),
            script_decides: false,
            parts: Default::default(),
            notes: Vec::new(),
            finder: Default::default(),
        };
        state.start_pacts();
        state.world.find_seas(&[]);
        Ok(state)
    }

    /// Sets the places for harbours on a land that does not come from a map file. Those
    /// without a coast are left out. Only before [`State::start`].
    pub fn set_harbors(&mut self, places: &[Pt]) {
        self.world.find_seas(places);
    }

    /// Changes the numbers of the rules, see [`numbers`](crate::numbers). Only before
    /// [`State::start`].
    pub fn set_numbers(&mut self, changes: &Changes) {
        self.numbers = Numbers::new(self.settings.options.pace, changes.clone());
    }

    /// The same for the players who run their towns like in the first game.
    pub fn set_first_numbers(&mut self, changes: &Changes) {
        self.first_numbers = Numbers::first(self.settings.options.first_pace, changes.clone());
    }

    /// Puts up the headquarters, one place per player, and prepares the land. After this
    /// the match runs.
    pub fn start(&mut self, places: &[Option<Pt>]) -> Result<(), LoadError> {
        self.start_on(places, false)
    }

    /// `water_known`: the map says where wells find water.
    fn start_on(&mut self, places: &[Option<Pt>], water_known: bool) -> Result<(), LoadError> {
        if self.settings.exploration == Exploration::FogOfWarExplored {
            self.remember_all();
        }
        let mut places = places.to_vec();
        if self.settings.random_start {
            self.rng.shuffle(&mut places);
        }
        for player in 0..self.players.len() {
            if !self.players[player].is_used() || self.is_guest(player as u8) {
                continue;
            }
            let place = places.get(player).copied().flatten().filter(|&p| self.world.size().contains(p));
            let Some(place) = place else {
                if self.players[player].is_first() {
                    continue; // He chooses himself.
                }
                return Err(LoadError::NoStart(player));
            };
            if self.object_at(place).is_some() {
                self.destroy_at(place);
            }
            self.new_headquarters(place, player as u8, self.settings.start_wares);
        }
        self.prepare_gold();
        if !water_known || self.settings.options.water == Water::Everywhere {
            self.prepare_water();
        }
        self.remove_lost_fish();
        for p in self.world.size().points() {
            self.update_quality(p);
        }
        self.start_contest();
        Ok(())
    }

    /// Loads a map of the original game or of its editor and starts the match.
    pub fn from_map(map: &Map, players: &[PlayerSetup], settings: Settings) -> Result<Self, LoadError> {
        Self::from_map_with(map, players, settings, &Changes::default())
    }

    /// The same with changed [`numbers`](crate::numbers).
    pub fn from_map_with(
        map: &Map,
        players: &[PlayerSetup],
        settings: Settings,
        changes: &Changes,
    ) -> Result<Self, LoadError> {
        let places: Vec<_> =
            map.start_positions().into_iter().map(|p| p.map(|(x, y)| Pt::new(x, y))).collect();
        Self::from_map_at(map, &places, players, settings, changes)
    }

    /// The same with other places for the headquarters than the map has; see
    /// [`State::headquarters_fits`].
    pub fn from_map_at(
        map: &Map,
        places: &[Option<Pt>],
        players: &[PlayerSetup],
        settings: Settings,
        changes: &Changes,
    ) -> Result<Self, LoadError> {
        let landscape = map.landscape()?;
        let (w, h) = (map.header.width, map.header.height);
        if !(2..=MAX_SIZE).contains(&w) || !(2..=MAX_SIZE).contains(&h) || h % 2 != 0 {
            return Err(LoadError::Size(w, h));
        }
        let size = Size::new(w, h);
        let mut land = S2Ground::flat(size, crate::ground::Surface::MEADOW);
        land.set_landscape(landscape);
        let mut harbors = Vec::new();
        // Return to the Roots looks only at the ground. (So do we where a map has no water.)
        let water_known =
            settings.options.pace == Pace::Original && size.points().any(|p| map.has_water(p.x, p.y));
        for p in size.points() {
            let (below, lower_right) = map.terrains(p.x, p.y);
            land.set_terrain(p, landscape, below, lower_right);
            land.set_height(p, map.at(Layer::Height, p.x, p.y));
            if let Some((kind, amount)) = map.resource(p.x, p.y) {
                let dry = water_known && kind == MapResource::Water && !map.has_water(p.x, p.y);
                land.set_resource(p, if dry { Resource::NOTHING } else { Resource::new(resource(kind), amount) });
            }
            if map.is_harbor(p.x, p.y) {
                harbors.push(p);
            }
        }
        let mut state = Self::new(Land::S2(land), players, settings)?;
        state.set_numbers(changes);
        for p in size.points() {
            if let Some(object) = map.object(p.x, p.y) {
                state.place_map_object(p, object);
            }
        }
        for p in size.points() {
            if let Some(animal) = map.animal(p.x, p.y) {
                let species = match animal {
                    Animal::Rabbit if state.rng.rand(2) == 0 => Species::WhiteRabbit,
                    Animal::Rabbit => Species::GreyRabbit,
                    Animal::Fox => Species::Fox,
                    Animal::Stag => Species::Stag,
                    Animal::Deer => Species::Deer,
                    Animal::Duck => Species::Duck,
                    Animal::Sheep => Species::Sheep,
                };
                state.spawn_animal(p, species);
            }
        }
        state.world.find_seas(&harbors);
        if state.settings.options.more_harbors {
            harbors.extend(state.more_harbors(&harbors));
            state.world.find_seas(&harbors);
        }
        state.start_on(places, water_known)?;
        Ok(state)
    }

    /// Is there room for a headquarters on a node of the land as it is? (Those of the maps
    /// stand where their makers wanted them.)
    pub fn headquarters_fits(&self, p: Pt) -> bool {
        let world = &self.world;
        world.quality[world.index(p)] >= Quality::Castle
            && world.owner(p) == 0
            && self.blocking(world.next(p, Dir::SE)) == Blocking::None
    }

    /// Is there room for a small house at least?
    pub fn house_fits(&self, p: Pt) -> bool {
        self.world.quality[self.world.index(p)] >= Quality::Hut
    }

    fn place_map_object(&mut self, p: Pt, object: MapObject) {
        if self.world.object(p).is_some() {
            return; // Part of a ruin.
        }
        match object {
            MapObject::Tree { kind, .. } => {
                self.plant_tree(p, kind, 3);
            }
            MapObject::Granite { kind, size } => {
                self.place_granite(p, kind, size);
            }
            MapObject::Decoration { picture, blocks } => {
                const STRANDED_SHIP: Picture = Picture { archive: 1, index: 0 };
                const CASTLE_RUIN: Picture = Picture { archive: 3, index: 6 };
                let picture = Picture::from(picture);
                let size = match picture {
                    CASTLE_RUIN => 2,
                    STRANDED_SHIP => 1,
                    _ => u8::from(blocks),
                };
                let id = self.place(p, Kind::Decoration(Decoration { picture, size }));
                if size == 2 {
                    for dir in [Dir::W, Dir::NW, Dir::NE] {
                        let wing = self.world.next(p, dir);
                        self.destroy_at(wing);
                        self.place(wing, Kind::Extension(id));
                    }
                }
            }
            MapObject::Headquarters { .. } | MapObject::Unknown { .. } => {}
        }
    }

    /// Option `ADDITIONAL_HARBOR_SPOTS`: a few more places for harbours at the coast, as far from
    /// all others as possible.
    pub(crate) fn more_harbors(&self, there: &[Pt]) -> Vec<Pt> {
        const MOST: usize = 4;
        const DISTANCE: u32 = 12;
        let size = self.world.size();
        let near = |p: Pt, all: &[Pt]| all.iter().map(|&h| size.distance(p, h)).min().unwrap_or(u32::MAX);
        // From the north-west there is often no way to the coast.
        let coast = |p: Pt| Dir::ALL.iter().any(|&d| d != Dir::NW && self.world.sea_from_coast(size.neighbour(p, d)) != 0);
        let mut all = there.to_vec();
        let mut free: Vec<Pt> = size
            .points()
            .filter(|&p| near(p, there) >= DISTANCE && self.calc_quality(p) == Quality::Castle && coast(p))
            .collect();
        while all.len() < there.len() + MOST {
            free.retain(|&p| near(p, &all) >= DISTANCE);
            // The first of the farthest.
            let Some(&best) = free.iter().rev().max_by_key(|&&p| near(p, &all)) else { break };
            all.push(best);
        }
        all.split_off(there.len())
    }

    /// Option: gold becomes something else.
    fn prepare_gold(&mut self) {
        let to = match self.settings.options.gold_deposits {
            GoldDeposits::Keep => return,
            GoldDeposits::Remove => ResourceKind::Nothing,
            GoldDeposits::ToIronOre => ResourceKind::Iron,
            GoldDeposits::ToCoal => ResourceKind::Coal,
            GoldDeposits::ToGranite => ResourceKind::Granite,
        };
        for p in self.world.size().points() {
            let there = self.world.land.resource(p);
            if there.kind == ResourceKind::Gold {
                self.world.land.set_resource(p, Resource::new(to, there.amount));
            }
        }
    }

    /// How much water a well finds depends on the land around, not on the map file. (Where the
    /// map file decides, this is not called.)
    fn prepare_water(&mut self) {
        const MOST: u32 = 7;
        let everywhere = self.settings.options.water == Water::Everywhere;
        for p in self.world.size().points() {
            match self.world.land.resource(p).kind {
                ResourceKind::Nothing if everywhere => {}
                ResourceKind::Water => {}
                _ => continue,
            }
            let humidity = self.world.around(p).iter().map(|s| u32::from(s.humidity)).min().unwrap_or(0);
            let amount = match humidity {
                0 => 0,
                _ if everywhere => MOST,
                _ => (humidity * MOST + 50) / 100,
            };
            let water = if humidity == 0 { Resource::NOTHING } else { Resource::new(ResourceKind::Water, amount as u8) };
            self.world.land.set_resource(p, water);
        }
    }

    /// Fish in a single node of water, or on land, cannot be caught.
    fn remove_lost_fish(&mut self) {
        let Size { w, h, .. } = self.world.size();
        for y in 0..h {
            let mut fish_before = false;
            for x in 0..w {
                let p = Pt::new(x, y);
                let fish = self.world.land.resource(p).has(ResourceKind::Fish);
                let world = &self.world;
                let good = fish
                    && world.is_water(p)
                    && (fish_before || world.size().neighbours(p).iter().any(|&n| world.is_water(n)));
                if fish && !good {
                    self.world.land.set_resource(p, Resource::NOTHING);
                }
                fish_before = good;
            }
        }
    }
}

fn resource(kind: MapResource) -> ResourceKind {
    match kind {
        MapResource::Water => ResourceKind::Water,
        MapResource::Fish => ResourceKind::Fish,
        MapResource::Coal => ResourceKind::Coal,
        MapResource::Iron => ResourceKind::Iron,
        MapResource::Gold => ResourceKind::Gold,
        MapResource::Granite => ResourceKind::Granite,
    }
}
