// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! New games on the maps of The Settlers III.
//!
//! [`start`] does everything. Where the land is shared with other games, the
//! two steps are used alone: [`land`] makes the ground out of a map, and
//! [`populate`] puts buildings, goods and settlers on whatever ground the
//! world has.

use crate::arena::BuildingId;
use crate::building::{Building, Part, stock, tower};
use crate::data;
use crate::geo::{Pos, at, nearest_first, rings};
use crate::goals::{Goals, MINUTE};
use crate::ground::{Ground, Standing};
use crate::kinds::{Arm, BuildingKind, Good, Landscape, MovableKind, People, Resource};
use crate::land::{S3Ground, Tile};
use crate::movable::machine;
use crate::player::{MAX_PLAYERS, Player};
use crate::mono;
use crate::numbers::{Numbers, Start};
use crate::state::{Options, State, World};
use std::collections::{BTreeMap, BTreeSet};
use wusel_formats_s3::map::types::{self, MapObject};
use wusel_formats_s3::map::{MapFile, StartGoods, TeamSetup};
use wusel_stats::Changes;

/// Who sits on a place of the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seat {
    pub people: People,
    pub team: u8,
}

/// How to start on a map.
#[derive(Clone, Debug, Default)]
pub struct Setup {
    /// By player number of the map; `None`: nobody plays there.
    pub seats: Vec<Option<Seat>>,
    pub options: Options,
    pub seed: u64,
    /// `None`: as the map says.
    pub start_goods: Option<StartGoods>,
    /// Play the mission of the map, if it is one. Without it the last team
    /// wins.
    pub mission: bool,
    /// The numbers of buildings and units that differ from the usual ones; see
    /// [`crate::numbers::stats`].
    pub numbers: Changes,
    /// Where a player begins instead of where the map says, with a tower and the usual goods
    /// and people; what the map has for him stays away. Best where [`first_tower_fits`].
    pub starts: Vec<Option<Pos>>,
}

impl Setup {
    /// Everybody plays the people the map gives them. Missions have fixed
    /// teams; on other maps all are against all, see [`Setup::set_teams`].
    pub fn of_map(map: &MapFile) -> Result<Setup, wusel_formats_s3::Error> {
        let seat = |(i, p): (usize, wusel_formats_s3::map::Player)| {
            let people = p.people.and_then(|p| People::from_name(p.name())).unwrap_or(People::Roman);
            Some(Seat { people, team: i as u8 })
        };
        let seats = map.players()?.into_iter().take(MAX_PLAYERS).enumerate().map(seat).collect();
        let mut setup = Setup { seats, mission: map.info()?.single_player, ..Default::default() };
        if setup.mission
            && let Some(teams) = map.team_setups()?.first()
        {
            setup.set_teams(teams);
        }
        Ok(setup)
    }

    fn start(&self, player: usize) -> Option<Pos> {
        self.starts.get(player).copied().flatten()
    }

    /// Do the goods there belong to the start of somebody who begins elsewhere, or does not
    /// play while others do so? `starts`: those of the map.
    fn left_alone(&self, starts: &[Pos], p: Pos) -> bool {
        const HOME: i32 = 40;
        if self.starts.iter().all(|s| s.is_none()) {
            return false;
        }
        let nearest = (0..starts.len()).min_by_key(|&i| (starts[i].distance(p), i));
        nearest.is_some_and(|i| starts[i].distance(p) < HOME && self.plays_as_on_map(i as u8).is_none())
    }

    /// Plays, and begins where the map says.
    fn plays_as_on_map(&self, player: u8) -> Option<Seat> {
        self.seats.get(player as usize).copied().flatten().filter(|_| self.start(player as usize).is_none())
    }

    /// Divides the players as the map suggests; see [`MapFile::team_setups`].
    pub fn set_teams(&mut self, teams: &TeamSetup) {
        for (seat, place) in self.seats.iter_mut().zip(&teams.places) {
            if let Some(seat) = seat {
                seat.team = place.team;
            }
        }
    }
}

/// What the player of a mission has to do. The missions of the first campaigns
/// and some of the later ones do not have it in the map; then all enemies have
/// to be defeated.
pub fn goals(map: &MapFile) -> Result<Goals, wusel_formats_s3::Error> {
    let conditions = map.win_conditions()?.unwrap_or_default();
    let building = |(player, kind)| Some((player, building_kind(kind)?));
    let good = |(kind, amount)| Some((Good::from_name(types::good(kind)?.name())?, amount as u32));
    let targets = conditions.destroy.unwrap_or_default();
    // Buildings this crate does not know cannot be told from destroyed ones:
    // then their owner has to be defeated, which includes them.
    let mut defeat = conditions.defeat.unwrap_or_default();
    for &(player, _) in targets.iter().filter(|&&t| building(t).is_none()) {
        if !defeat.contains(&player) {
            defeat.push(player);
        }
    }
    Ok(Goals {
        player: 0,
        defeat,
        destroy: targets.into_iter().filter_map(building).collect(),
        conquer: conditions.conquer.unwrap_or_default().iter().map(|&(x, y)| at(x.into(), y.into())).collect(),
        survive: conditions.survive.unwrap_or_default().iter().map(|&(p, m)| (p, m as u32 * MINUTE)).collect(),
        store: conditions.produce.unwrap_or_default().into_iter().filter_map(good).collect(),
    })
}

/// Things of the map there was no room for, by name.
pub type LeftOut = Vec<(&'static str, Pos)>;

/// Starts a game on a map.
pub fn start(map: &MapFile, setup: &Setup) -> Result<(State, LeftOut), wusel_formats_s3::Error> {
    let (ground, mut left_out) = land(map, setup)?;
    let mut state = State::new(ground, players(map, setup)?, setup.options, setup.seed);
    state.set_numbers(&setup.numbers);
    let placed = state.with(|w| populate(w, map, setup)).unwrap_or(Ok(Vec::new()))?;
    left_out.extend(placed);
    Ok((state, left_out))
}

/// The land before anybody has come, to look at: nobody's buildings, settlers or goods.
pub fn empty(map: &MapFile, options: Options) -> Result<State, wusel_formats_s3::Error> {
    let setup = Setup { options, ..Default::default() };
    let (ground, _) = land(map, &setup)?;
    Ok(State::new(ground, players(map, &setup)?, options, 0))
}

/// By tile of a land without anybody: does the first tower of every people fit there as the
/// land is, without much digging?
pub fn first_tower_fits(ground: &dyn Ground, size: (i32, i32)) -> Vec<bool> {
    const STEEP: u8 = 12;
    let towers: Vec<_> = People::ALL.iter().filter_map(|&p| data::building(p, BuildingKind::Tower)).collect();
    let is_good = |p: Pos| {
        ground.inside(p) && !ground.is_protected(p) && !ground.is_blocked(p)
            && towers.iter().all(|t| t.ground.contains(&ground.landscape(p)))
    };
    let (w, h) = size;
    let index = |x: i32, y: i32| (x + y * w) as usize;
    let places = || (0..h).flat_map(|y| (0..w).map(move |x| at(x, y)));
    let height: Vec<u8> = places().map(|p| ground.height(p)).collect();
    // how many good tiles follow to the right, this one included
    let mut good: Vec<u8> = places().map(|p| is_good(p).into()).collect();
    for y in 0..h {
        for x in (0..w - 1).rev().filter(|x| good[index(*x, y)] > 0).collect::<Vec<_>>() {
            good[index(x, y)] = good[index(x + 1, y)].saturating_add(1);
        }
    }
    // the ground plans of all towers together, as rows of tiles
    let mut area: Vec<(i32, i32)> = towers.iter().flat_map(|t| t.area.iter().map(|&(dx, dy)| (dy, dx))).collect();
    area.sort();
    area.dedup();
    let mut rows: Vec<(i32, i32, u8)> = Vec::new();
    for (dy, dx) in area {
        match rows.last_mut() {
            Some((x, y, n)) if *y == dy && *x + i32::from(*n) == dx => *n += 1,
            _ => rows.push((dx, dy, 1)),
        }
    }
    let mut fits = vec![false; good.len()];
    let most = |v: fn(&(i32, i32, u8)) -> i32| rows.iter().map(v).max().unwrap_or(0).max(0);
    let (left, right, top, bottom) = (most(|r| -r.0), most(|r| r.0 + i32::from(r.2)), most(|r| -r.1), most(|r| r.1 + 1));
    for (y, x) in (top..h - bottom).flat_map(|y| (left..w - right).map(move |x| (y, x))) {
        let first = |&(dx, dy, _): &(i32, i32, u8)| index(x + dx, y + dy);
        let (mut low, mut high) = (u8::MAX, 0);
        fits[index(x, y)] = !rows.is_empty()
            && rows.iter().all(|r| good[first(r)] >= r.2)
            && rows.iter().all(|r| {
                for &h in &height[first(r)..first(r) + usize::from(r.2)] {
                    (low, high) = (low.min(h), high.max(h));
                }
                high - low <= STEEP
            });
    }
    fits
}

/// The players of a map, for [`State::on_shared`].
pub fn players(map: &MapFile, setup: &Setup) -> Result<Vec<Player>, wusel_formats_s3::Error> {
    let of_map = map.players()?;
    let more = setup.starts.len().max(of_map.len());
    let player = |i: usize| {
        let seat = setup.seats.get(i).copied().flatten();
        let mut player = Player::new(seat.map_or(People::Roman, |s| s.people), seat.map_or(i as u8, |s| s.team));
        player.playing = seat.is_some();
        let on_map = |p: &wusel_formats_s3::map::Player| at(p.start_x.min(i16::MAX as u32) as i32, p.start_y.min(i16::MAX as u32) as i32);
        player.start = setup.start(i).or(of_map.get(i).map(on_map)).unwrap_or_default();
        player
    };
    Ok((0..more.min(MAX_PLAYERS)).map(player).collect())
}

/// The land of a map with its trees and stones, but without anything that
/// belongs to somebody.
pub fn land(map: &MapFile, setup: &Setup) -> Result<(S3Ground, LeftOut), wusel_formats_s3::Error> {
    let area = map.area()?;
    let (w, h) = (area.size as i32, area.height as i32);
    let numbers = Numbers::new(&mono::base(&setup.options), setup.numbers.clone());
    let tile = |p: Pos| {
        let Some(t) = area.tile(p.x as u32, p.y as u32) else { return Tile::default() };
        let landscape = t.landscape_type().and_then(|l| Landscape::from_name(l.name())).unwrap_or(Landscape::Grass);
        let resource = types::Resource::from_map_id(t.resource).filter(|_| t.resource_amount > 0);
        let resource = resource.map_or(Resource::Nothing, resource_kind);
        // heights go up to 127 and amounts to 50 here, both rounded
        let height = (t.height as u32 * 254 + 225) / 450;
        let part = if resource == Resource::Fish { numbers.fish } else { numbers.ore };
        let amount = ((t.resource_amount as u32 * 254 + 15) / 30 * part + 50) / 100;
        let amount = if resource == Resource::Nothing { 0 } else { amount.min(255) as u8 };
        Tile { landscape, height: height.min(127) as u8, resource, amount }
    };
    let mut ground = S3Ground::new(w, h, setup.seed ^ 0x5333, tile);
    ground.put_waves();

    // buildings come first, so nothing may grow where they will stand
    let mut taken = BTreeSet::new();
    for (player, kind, pos) in buildings(map, setup)? {
        let people = setup.plays_as_on_map(player).map(|s| s.people);
        if let Some(b) = people.and_then(|p| data::building(p, kind)) {
            taken.extend(b.area_at(pos));
        }
    }
    let mut left_out = Vec::new();
    let mut decorations = Vec::new();
    for p in ground.places() {
        let Some(object) = area.tile(p.x as u32, p.y as u32).and_then(|t| types::map_object(t.object)) else {
            continue;
        };
        let is_free = |ground: &S3Ground| rings(p, 0, 1).all(|q| !taken.contains(&q)) && !ground.is_protected(p);
        match object {
            MapObject::Tree(kind) => {
                if taken.contains(&p) || !ground.put_tree_of(p, kind + 1) {
                    left_out.push(("tree", p));
                }
            }
            MapObject::Sapling => {
                if taken.contains(&p) || !ground.put_sapling(p) {
                    left_out.push(("tree", p));
                }
            }
            MapObject::CuttableStone(left) => {
                if !is_free(&ground) || !ground.put_stone(p, left) {
                    left_out.push(("stone", p));
                }
            }
            MapObject::Decoration(..) => {
                let number = area.tile(p.x as u32, p.y as u32).map_or(0, |t| t.object);
                decorations.push((p, number));
            }
        }
    }
    for (p, number) in decorations {
        if !taken.contains(&p) && !ground.put_decoration(p, number) {
            left_out.push(("decoration", p));
        }
    }
    Ok((ground, left_out))
}

fn resource_kind(r: types::Resource) -> Resource {
    match r {
        types::Resource::Fish => Resource::Fish,
        types::Resource::Coal => Resource::Coal,
        types::Resource::IronOre => Resource::IronOre,
        types::Resource::GoldOre => Resource::GoldOre,
        types::Resource::Gems => Resource::Gemstone,
        types::Resource::Sulfur => Resource::Brimstone,
    }
}

/// By the number on the map.
fn building_kind(number: u8) -> Option<BuildingKind> {
    match number {
        _ if types::MACHINE_HALLS.contains(&number) => Some(BuildingKind::MachineHall),
        types::POWDER_WORKS => Some(BuildingKind::PowderMaker),
        _ => BuildingKind::from_name(types::building(number)?.name()),
    }
}

/// The same; there is only one number for the machines of all peoples.
fn settler_kind(number: u8, people: People) -> Option<MovableKind> {
    match number {
        types::MACHINE => Some(MovableKind::machine_of(people)),
        types::POWDER_WORKER => Some(MovableKind::PowderMaker),
        _ => MovableKind::from_name(types::settler(number)?.name()).map(|kind| people.own(kind)),
    }
}

/// The buildings of those who play where the map says.
fn buildings(map: &MapFile, setup: &Setup) -> Result<Vec<(u8, BuildingKind, Pos)>, wusel_formats_s3::Error> {
    let plays = |player: u8| setup.plays_as_on_map(player).is_some();
    let building = |b: &wusel_formats_s3::map::MapBuilding| {
        let kind = building_kind(b.kind)?;
        plays(b.player).then_some((b.player, kind, at(b.x as i32, b.y as i32)))
    };
    Ok(map.buildings()?.iter().filter_map(building).collect())
}

/// The soldiers the map puts into its buildings, by place.
fn garrisons(map: &MapFile) -> Result<BTreeMap<Pos, Vec<MovableKind>>, wusel_formats_s3::Error> {
    let soldiers = |b: &wusel_formats_s3::map::MapBuilding| {
        let arms = [(Arm::Swordsman, b.swordsmen), (Arm::Pikeman, b.pikemen), (Arm::Bowman, b.bowmen)];
        let ranks = arms.into_iter().flat_map(|(arm, ranks)| (0..).zip(ranks).map(move |(l, n)| (arm, l, n)));
        ranks.flat_map(|(arm, l, n)| std::iter::repeat_n(MovableKind::soldier(arm, l), n as usize)).collect()
    };
    // the numbers of a building without the mark mean nothing
    let manned = map.buildings()?.into_iter().filter(|b| b.manned);
    Ok(manned.map(|b| (at(b.x as i32, b.y as i32), soldiers(&b))).collect())
}

/// Puts the soldiers of the map into a tower. If there are none, one swordsman
/// holds it, as in JSettlers.
fn man_tower(w: &mut World<'_>, id: BuildingId, soldiers: &[MovableKind], left_out: &mut LeftOut) {
    let people = w.s.buildings.get(id).map_or(People::Roman, |b| b.people);
    for &kind in soldiers {
        if tower::station(w, id, people.own(kind)).is_none()
            && let Some(at) = w.s.buildings.get(id).map(|b| b.pos)
        {
            left_out.push((kind.name(), at));
        }
    }
    let is_empty = |b: &Building| matches!(&b.part, Part::Tower(t) if !t.is_manned());
    if w.s.buildings.get(id).is_some_and(is_empty) {
        tower::station(w, id, MovableKind::Swordsman1);
    }
}

/// Puts everything that belongs to the players on the ground.
pub fn populate(w: &mut World<'_>, map: &MapFile, setup: &Setup) -> Result<LeftOut, wusel_formats_s3::Error> {
    let mut left_out = Vec::new();
    if setup.mission {
        w.s.goals = Some(goals(map)?);
    }
    let buildings = buildings(map, setup)?;
    let garrisons = garrisons(map)?;
    let settlers: Vec<(u8, MovableKind, Pos)> = map
        .settlers()?
        .iter()
        .filter_map(|s| {
            let seat = setup.plays_as_on_map(s.player)?;
            let kind = settler_kind(s.kind, seat.people)?;
            Some((s.player, kind, at(s.x as i32, s.y as i32)))
        })
        .collect();
    let empty = map.buildings()?.is_empty() && map.settlers()?.is_empty();
    if empty || setup.starts.iter().any(|s| s.is_some()) {
        let goods = match setup.start_goods {
            Some(goods) => goods,
            None => map.info()?.start_goods,
        };
        for player in 0..w.s.players.len() as u8 {
            if w.s.players[player as usize].playing && (empty || setup.start(player as usize).is_some()) {
                left_out.extend(start_with_tower(w, player, goods));
            }
        }
    }
    // towers first: they take the land the rest needs
    for &(player, kind, pos) in buildings.iter().filter(|b| b.1.is_military()) {
        if let Some(id) = place_building(w, player, kind, pos, &mut left_out) {
            man_tower(w, id, garrisons.get(&pos).map_or(&[], |g| g), &mut left_out);
        }
    }
    let mut others: Vec<_> = buildings.iter().filter(|b| !b.1.is_military()).collect();
    others.sort_by_key(|(_, _, pos)| (pos.y, pos.x));
    for &&(player, kind, pos) in &others {
        place_building(w, player, kind, pos, &mut left_out);
    }
    // JSettlers goes row by row, and goods lying in a storage area keep it from
    // being built
    let starts: Vec<Pos> = map.players()?.iter().map(|p| at(p.start_x.min(9999) as i32, p.start_y.min(9999) as i32)).collect();
    for stack in map.stacks()? {
        let pos = at(stack.x as i32, stack.y as i32);
        if setup.left_alone(&starts, pos) {
            continue;
        }
        let good = types::good(stack.kind).and_then(|g| Good::from_name(g.name())).filter(|g| g.is_droppable());
        let Some(good) = good else { continue };
        if !place_goods(w, pos, good, stack.count) {
            left_out.push((good.name(), pos));
        }
    }
    for id in w.s.buildings.ids() {
        for &good in Good::droppable() {
            stock::update_offers(w, id, good);
        }
    }
    for (player, kind, pos) in settlers {
        if !place_movable(w, player, kind, pos) {
            left_out.push((kind.name(), pos));
        }
    }
    Ok(left_out)
}

fn place_building(
    w: &mut World<'_>,
    player: u8,
    kind: BuildingKind,
    pos: Pos,
    left_out: &mut LeftOut,
) -> Option<BuildingId> {
    let id = w.add_building(player, kind, pos, true);
    if id.is_none() {
        left_out.push((kind.name(), pos));
    }
    id
}

fn place_goods(w: &mut World<'_>, p: Pos, good: Good, amount: u8) -> bool {
    if !w.g.inside(p) || w.g.is_blocked(p) {
        return false;
    }
    (0..amount).all(|_| w.has_room(p) && w.drop_good(p, good))
}

fn place_movable(w: &mut World<'_>, player: u8, kind: MovableKind, p: Pos) -> bool {
    let passes = w.g.passage(p);
    let fits = passes == if kind.is_ship() { crate::kinds::Passage::Sea } else { crate::kinds::Passage::Land };
    let is_free = w.g.inside(p) && fits && w.g.standing(p) == Standing::Nobody;
    if is_free {
        let id = w.add_movable(kind, player, p);
        machine::fill(w, id);
    }
    is_free
}

/// Goods and people of a player who begins with nothing but a tower, as usual; the goods in the order they
/// are laid around it. A game has its own list: [`crate::numbers::Numbers::start`].
pub(crate) fn usual_start(goods: StartGoods) -> (&'static [(Good, u8)], &'static [(MovableKind, u8)]) {
    use Good::*;
    use MovableKind::{Bearer, Bowman1, Donkey, Miner, Pikeman1, Smith, Swordsman1};
    match goods {
        StartGoods::Low => (
            &[
                (Plank, 8), (Plank, 4), (Stone, 8), (Stone, 4), (Blade, 5), (Hammer, 6), (Axe, 3), (Pick, 2),
                (Saw, 1),
            ],
            &[(Miner, 2), (Smith, 1), (Bowman1, 1), (Pikeman1, 1), (Swordsman1, 6), (Bearer, 16)],
        ),
        StartGoods::Medium => (
            &[
                (Plank, 8), (Plank, 8), (Plank, 8), (Plank, 1), (Stone, 8), (Stone, 8), (Stone, 8), (Stone, 1),
                (Blade, 8), (Blade, 2), (Hammer, 8), (Hammer, 7), (Axe, 6), (Pick, 4), (Saw, 2), (FishingRod, 1),
                (Scythe, 1), (Fish, 3), (Bread, 7), (Meat, 5), (Coal, 8), (Coal, 7), (IronOre, 5),
            ],
            &[
                (Miner, 4), (Smith, 2), (Bowman1, 2), (Pikeman1, 2), (Swordsman1, 10), (Bearer, 32), (Donkey, 4),
            ],
        ),
        StartGoods::High => (
            &[
                (Plank, 8), (Plank, 8), (Plank, 8), (Plank, 6), (Stone, 8), (Stone, 8), (Stone, 8), (Stone, 7),
                (Blade, 8), (Blade, 7), (Hammer, 8), (Hammer, 8), (Hammer, 8), (Hammer, 1), (Axe, 8), (Pick, 5),
                (Saw, 3), (FishingRod, 2), (Scythe, 3), (Coal, 8), (Coal, 8), (Coal, 8), (Coal, 2), (IronOre, 8),
                (IronOre, 4), (Fish, 7), (Bread, 8), (Meat, 8), (Bread, 7),
            ],
            &[
                (Miner, 6), (Smith, 3), (Bowman1, 4), (Pikeman1, 4), (Swordsman1, 12), (Bearer, 50), (Donkey, 6),
            ],
        ),
    }
}

/// How far from the start a place for the tower is looked for.
const START_RADIUS: i32 = 20;

/// Where the people of a new player wait, from the tower: soldiers with close
/// weapons in front of it, bowmen to the right and pikemen to the left of them,
/// animals beside the goods, everybody else behind.
fn camp(kind: MovableKind) -> (i32, i32) {
    match kind.arm() {
        _ if kind == MovableKind::Donkey => (4, 8),
        Some(Arm::Bowman) => (15, 12),
        Some(Arm::Pikeman) => (-3, 12),
        Some(Arm::Swordsman) => (8, 16),
        None => (-7, -15),
    }
}

/// How far from its place a group or the goods may spread.
const CAMP_RADIUS: i32 = 30;

/// Which places around a start are taken, for the question how close to them another one is. With a
/// start of thousands it is asked millions of times.
struct Taken {
    center: Pos,
    /// By place of a square: [`ON_IT`], [`BESIDE`], [`TWO_AWAY`].
    marks: Vec<u8>,
}

/// Somebody is here, at most one step away, exactly two steps away.
const ON_IT: u8 = 1;
const BESIDE: u8 = 2;
const TWO_AWAY: u8 = 4;

impl Taken {
    /// A group stands up to 20 steps from the start, and spreads from there.
    const REACH: i32 = CAMP_RADIUS + 32;

    fn new(center: Pos) -> Self {
        let side = 2 * Self::REACH as usize + 1;
        Taken { center, marks: vec![0; side * side] }
    }

    fn index(&self, p: Pos) -> Option<usize> {
        let (x, y) = (p.x as i32 - self.center.x as i32 + Self::REACH, p.y as i32 - self.center.y as i32 + Self::REACH);
        let side = 2 * Self::REACH + 1;
        ((0..side).contains(&x) && (0..side).contains(&y)).then(|| (x + y * side) as usize)
    }

    fn add(&mut self, p: Pos) {
        for (radius, mark) in [(0, ON_IT | BESIDE), (1, BESIDE), (2, TWO_AWAY)] {
            for q in rings(p, radius, radius) {
                if let Some(i) = self.index(q) {
                    self.marks[i] |= mark;
                }
            }
        }
    }

    fn has(&self, p: Pos, mark: u8) -> bool {
        self.index(p).is_some_and(|i| self.marks[i] & mark != 0)
    }

    /// Everybody is at least so many steps away: 1 or 2.
    fn leaves(&self, p: Pos, apart: i32) -> bool {
        !self.has(p, if apart > 1 { BESIDE } else { ON_IT })
    }
}

/// A tower at the player's start, the goods close around it and the people in
/// groups.
pub fn start_with_tower(w: &mut World<'_>, player: u8, goods: StartGoods) -> LeftOut {
    let mut left_out = Vec::new();
    let wanted = w.s.players[player as usize].start;
    let tribe = w.s.players[player as usize].people;
    // on a few maps something stands in the way
    let start = data::building(tribe, BuildingKind::Tower).and_then(|tower| {
        let fits = |p: &Pos| tower.area_at(*p).all(|q| w.g.inside(q) && !w.g.is_protected(q) && !w.g.is_blocked(q));
        rings(wanted, 0, START_RADIUS).find(fits)
    });
    let start = start.unwrap_or(wanted);
    if let Some(id) = place_building(w, player, BuildingKind::Tower, start, &mut left_out) {
        man_tower(w, id, &[], &mut left_out);
    }
    let Start { goods, people } = w.s.numbers.start(goods).clone();
    let is_free = |w: &World<'_>, p: Pos| {
        w.g.inside(p) && !w.g.is_blocked(p) && !w.g.is_protected(p) && w.g.standing(p) == Standing::Nobody
    };
    // nobody may begin on the other side of a river
    let home = rings(start, 1, START_RADIUS).find(|&p| is_free(w, p)).unwrap_or(start);
    let is_near = |w: &World<'_>, p: Pos| is_free(w, p) && w.g.connected(home, p, false);

    let around = nearest_first(start, CAMP_RADIUS);
    let mut stacks = Taken::new(start);
    for (good, amount) in goods {
        let place = |apart: i32| around.iter().copied().find(|&p| is_near(w, p) && stacks.leaves(p, apart));
        let place = place(2).or_else(|| place(1));
        place.into_iter().for_each(|p| stacks.add(p));
        if !place.is_some_and(|p| place_goods(w, p, good, amount)) {
            left_out.push((good.name(), start));
        }
    }
    let mut taken = Taken::new(start);
    let list = &people;
    let people = list.iter().flat_map(|&(kind, count)| std::iter::repeat_n(tribe.own(kind), count as usize));
    for kind in people {
        let place = start.plus(camp(kind));
        let fits = |w: &World<'_>, apart: i32, p: Pos| {
            is_near(w, p) && taken.leaves(p, apart) && !stacks.has(p, ON_IT)
        };
        // They stand as they came, not in rows and not close together: anywhere in a circle with nearly
        // five fields for each of the group (18 of them within 5 fields, 38 within 8 in the original).
        let group = list.iter().filter(|&&(k, _)| camp(tribe.own(k)) == camp(kind)).map(|&(_, count)| count as i32).sum::<i32>();
        let smallest = (2..CAMP_RADIUS).find(|r| 3 * r * (r + 1) + 1 >= group * 47 / 10).unwrap_or(CAMP_RADIUS);
        let nearest = rings(place, 0, CAMP_RADIUS).find(|&p| fits(w, 2, p));
        let loose = nearest.map(|nearest| {
            let radius = nearest.distance(place).max(smallest);
            let mut free: Vec<Pos> = rings(place, 0, radius).filter(|&p| fits(w, 2, p)).collect();
            // nobody stands alone: the nearest is two steps away
            let beside = |p: &Pos| taken.has(*p, TWO_AWAY);
            if free.iter().any(beside) {
                free.retain(beside);
            }
            free[w.s.rng.range(0, free.len() as i32 - 1) as usize]
        });
        let place = |apart: i32| rings(start, 0, CAMP_RADIUS).find(|&p| fits(w, apart, p));
        let place = loose.or_else(|| place(2)).or_else(|| place(1));
        place.into_iter().for_each(|p| taken.add(p));
        if !place.is_some_and(|p| place_movable(w, player, kind, p)) {
            left_out.push((kind.name(), start));
        }
    }
    left_out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goods_and_people_of_a_new_player() {
        let land = S3Ground::new(160, 160, 1, |p| {
            // a river behind the tower
            let landscape = if (40..46).contains(&p.y) { Landscape::Water8 } else { Landscape::Grass };
            Tile { landscape, ..Tile::default() }
        });
        let mut player = Player::new(People::Roman, 0);
        player.start = at(80, 60);
        let mut state = State::new(land, vec![player], Options::default(), 7);
        let left_out = state.with(|w| start_with_tower(w, 0, StartGoods::High)).unwrap();
        assert!(left_out.is_empty(), "{left_out:?}");
        let mut stacks = 0;
        for y in 0..160 {
            for x in 0..160 {
                let amount = state.with(|w| Good::ALL.iter().map(|&g| w.stack_size(at(x, y), g) as u32).sum::<u32>());
                if amount.is_some_and(|a| a > 0) {
                    stacks += 1;
                    assert!(at(80, 60).distance(at(x, y)) <= 10, "goods at {x}, {y}");
                }
            }
        }
        let goods = usual_start(StartGoods::High).0.len();
        assert_eq!(stacks, goods);
        for m in state.movables.iter().filter(|m| m.visible) {
            assert!(m.pos.y > 45, "{:?} is on the other side", m.kind);
            match m.kind.arm() {
                Some(_) => assert!(m.pos.y > 64, "{:?} at {:?}", m.kind, m.pos),
                None if m.kind == MovableKind::Donkey => assert!(at(84, 68).distance(m.pos) < 8),
                None => assert!(m.pos.y < 62, "{:?} at {:?}", m.kind, m.pos),
            }
        }
        // two steps from each other, but not in rows
        let all: Vec<Pos> = state.movables.iter().filter(|m| m.visible).map(|m| m.pos).collect();
        let near = |p: &Pos| all.iter().filter(|q| *q != p).map(|q| q.distance(*p)).min();
        assert!(all.iter().all(|p| near(p) >= Some(2)), "{all:?}");
        assert!(all.iter().any(|p| p.x % 2 == 0) && all.iter().any(|p| p.x % 2 != 0), "{all:?}");
    }

    #[test]
    fn taken_places_are_told_like_by_their_distance() {
        let start = at(100, 90);
        let mut taken = Taken::new(start);
        let mut all: Vec<Pos> = Vec::new();
        for step in 0..40 {
            for p in rings(start, 0, CAMP_RADIUS + 16).step_by(7) {
                let far = |apart: i32| all.iter().all(|s| s.distance(p) >= apart);
                assert_eq!([1, 2].map(|apart| taken.leaves(p, apart)), [1, 2].map(far), "{p:?}");
                assert_eq!(taken.has(p, ON_IT), all.contains(&p), "{p:?}");
                assert_eq!(taken.has(p, TWO_AWAY), all.iter().any(|s| s.distance(p) == 2), "{p:?}");
            }
            let next = start.plus((step * 37 % 91 - 45, step * 53 % 91 - 45));
            taken.add(next);
            all.push(next);
        }
    }

    /// Read from three pictures of the original on open ground, field by field.
    #[test]
    fn goods_lie_where_the_original_has_them() {
        use Good::*;
        let low = [
            (Plank, 8, (-1, 2)), (Plank, 4, (-3, -1)), (Stone, 8, (-3, -3)), (Blade, 5, (2, -2)), (Hammer, 6, (4, 1)),
            (Axe, 3, (4, 3)), (Pick, 2, (1, 4)), (Saw, 1, (-3, 1)),
        ];
        let medium = [
            (Plank, 8, (-1, 2)), (Plank, 8, (-3, -1)), (Plank, 8, (-3, -3)), (Stone, 8, (2, -2)), (Stone, 8, (4, 1)),
            (Stone, 8, (4, 3)), (Blade, 8, (-3, 1)), (Hammer, 8, (3, 5)), (Hammer, 7, (-2, 3)), (Axe, 6, (-5, -2)),
            (Pick, 4, (-4, -5)), (FishingRod, 1, (4, -1)), (Saw, 2, (-5, -4)), (Scythe, 1, (5, 5)), (Fish, 3, (0, 5)),
            (Bread, 7, (-5, 0)), (Coal, 7, (3, -3)), (Meat, 5, (6, 3)), (IronOre, 5, (2, 6)),
        ];
        let high = [
            (Plank, 8, (-1, 2)), (Plank, 8, (-3, -1)), (Plank, 8, (-3, -3)), (Stone, 8, (2, -2)), (Stone, 8, (4, 1)),
            (Stone, 8, (4, 3)), (Stone, 7, (1, 4)), (Blade, 7, (0, -4)), (Hammer, 8, (3, 5)), (Hammer, 8, (-2, 3)),
            (Hammer, 8, (-5, -2)), (Axe, 8, (-5, -4)), (Pick, 5, (4, -1)), (Saw, 3, (5, 5)), (FishingRod, 2, (0, 5)),
            (Scythe, 3, (-5, 0)), (Coal, 8, (6, 3)), (Coal, 8, (3, -3)), (Coal, 2, (2, 6)), (IronOre, 8, (-4, 2)),
            (IronOre, 4, (6, 1)), (Fish, 7, (1, -5)), (Bread, 8, (-1, -6)), (Meat, 8, (-6, -6)), (Bread, 7, (4, 7)),
        ];
        for (goods, places) in [(StartGoods::Low, &low[..]), (StartGoods::Medium, &medium[..]), (StartGoods::High, &high[..])] {
            let mut player = Player::new(People::Roman, 0);
            player.start = at(80, 80);
            let mut state = State::new(S3Ground::new(160, 160, 1, |_| Tile::default()), vec![player], Options::default(), 7);
            state.with(|w| start_with_tower(w, 0, goods)).unwrap();
            for &(good, amount, place) in places {
                let there = state.with(|w| w.stack_size(at(80, 80).plus(place), good)).unwrap();
                assert_eq!(there as u8, amount, "{} at {place:?}, {goods:?}", good.name());
            }
        }
    }

    /// With room around, the carriers and craftsmen stand as loosely as in the original: 38 people
    /// with medium goods, about 18 of them within 5 fields and all within 8.
    #[test]
    fn people_stand_loosely() {
        for seed in 1..6 {
            let mut player = Player::new(People::Roman, 0);
            player.start = at(80, 80);
            let mut state = State::new(S3Ground::new(160, 160, 1, |_| Tile::default()), vec![player], Options::default(), seed);
            state.with(|w| start_with_tower(w, 0, StartGoods::Medium)).unwrap();
            let middle = at(80, 80).plus(camp(MovableKind::Bearer));
            let behind = state.movables.iter().filter(|m| m.visible && m.kind.arm().is_none() && m.kind != MovableKind::Donkey);
            let away: Vec<i32> = behind.map(|m| m.pos.distance(middle)).collect();
            let within = |r: i32| away.iter().filter(|&&d| d <= r).count();
            assert_eq!(away.len(), 38);
            let all: Vec<Pos> = state.movables.iter().filter(|m| m.visible).map(|m| m.pos).collect();
            let nearest = |p: &Pos| all.iter().filter(|q| *q != p).map(|q| q.distance(*p)).min();
            assert!(all.iter().all(|p| nearest(p) == Some(2)), "{all:?}");
            assert!((11..=23).contains(&within(5)) && within(9) == 38, "{away:?}");
        }
    }
}
