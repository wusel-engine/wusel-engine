// SPDX-License-Identifier: GPL-3.0-or-later

//! What the map editor asks about buildings of Settlers III and IV, answered by the rules of a
//! match: a small one begins on the piece of the map around the place, and is asked whether its
//! player could build there.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use wusel_formats_s3::map::types;
use wusel_game::game::Game as S4;
use wusel_game::ids::building;
use wusel_game::military::bt;
use wusel_game::rules::Rules;
use wusel_game::world::{flag, ground};
use wusel_game::grid::{Pos as S4Pos, Spiral};
use wusel_game::{folk, shore};
use wusel_map::doc::{Document, Game, ThingKind};
use wusel_map::grid::{Hex, hex};
use wusel_map::houses::{self, Houses, Obstacle, Plan, Wish, piece, tribes};
use wusel_map::{formats, names};
use wusel_s3::kinds::{BuildingKind, People, SoldierClass};
use wusel_s3::{data, geo, load, state::State};

/// So many steps from one piece of the map to the next: the same small match answers for all
/// places in between.
const STEP: i32 = 32;
/// How far around them the pieces go. Settlers III needs every guard house whose land may reach
/// the place; in IV the map itself says whose the land is.
const AROUND_S3: i32 = 64;
const AROUND_S4: i32 = 32;
/// Settlers IV builds nothing nearer to the edge.
const EDGE_S4: i32 = 16;
/// How many small matches are kept.
const KEPT: usize = 8;

type Plans = HashMap<(Game, String, String), Option<Arc<Plan>>>;
type Load = Box<dyn FnOnce() -> Option<Arc<Rules>> + Send>;

/// The rules of both games. Those of Settlers IV come from its files, which are read when somebody
/// first asks.
pub struct Rulers {
    s4: LazyLock<Option<Arc<Rules>>, Load>,
    plans: Mutex<Plans>,
    /// The newest last.
    rooms: Mutex<Vec<Room>>,
}

/// What a small match was made for.
#[derive(Clone, PartialEq, Eq)]
struct Key {
    state: u64,
    instead: Option<usize>,
    owner: u8,
    tribe: String,
    corner: (i32, i32),
}

struct Room {
    key: Key,
    land: Land,
}

enum Land {
    S3(Box<State>),
    S4(Box<S4>),
}

impl Rulers {
    pub fn new(s4: impl FnOnce() -> Option<Arc<Rules>> + Send + 'static) -> Rulers {
        Rulers { s4: LazyLock::new(Box::new(s4)), plans: Mutex::default(), rooms: Mutex::default() }
    }

    fn make_plan(&self, game: Game, tribe: &str, name: &str) -> Option<Plan> {
        let number = names::thing_number(game, ThingKind::Building, name)?;
        match game {
            Game::S3 => {
                let kind = s3_kind(number)?;
                let b = data::building(s3_people(tribe)?, kind)?;
                let all = |list: &[(i32, i32)]| list.iter().map(|p| hex(p.0, p.1)).collect::<Vec<Hex>>();
                let of = |class: SoldierClass| b.garrison.iter().filter(|g| g.class == class).count() as u8;
                Some(Plan {
                    floor: all(&b.area),
                    walls: all(&b.blocked),
                    flat: if b.mine { Vec::new() } else { all(&b.area) },
                    door: hex(b.door.0, b.door.1),
                    land: s3_land(wusel_s3::numbers::Numbers::default().house(kind).territory),
                    places: (of(SoldierClass::Infantry), of(SoldierClass::Bowman)),
                })
            }
            Game::S4 => {
                let rules = self.s4.as_ref()?;
                let b = rules.data.buildings.get(usize::from(s4_tribe(tribe)?))?.get(&i32::from(number))?;
                let all = |m: &wusel_formats::gamedata::Mask| m.cells(b.hotspot).map(|p| hex(p.0, p.1)).collect::<Vec<Hex>>();
                let of = |top: bool| b.soldiers.iter().filter(|s| s.top == top).count() as u8;
                let holds = bt::is_tower(number);
                Some(Plan {
                    floor: all(&b.footprint),
                    walls: all(&b.block),
                    flat: if is_s4_mine(number) { Vec::new() } else { all(&b.dig) },
                    door: hex(b.door.0, b.door.1),
                    land: s4_land(rules.numbers.territory_entries(number)),
                    places: if holds { (of(false), of(true)) } else { (0, 0) },
                })
            }
            _ => None,
        }
    }

    /// One answer for one tribe.
    fn ask(&self, doc: &Document, state: u64, w: &Wish, tribe: &str) -> Result<(), Obstacle> {
        let game = doc.ground();
        let number = names::thing_number(game, ThingKind::Building, w.name).ok_or(Obstacle::Tribe)?;
        let plan = self.plan(game, tribe, w.name).ok_or(Obstacle::Tribe)?;
        let (width, height) = doc.size();
        let (x, y) = (w.at as i32 % i32::from(width), w.at as i32 / i32::from(width));
        let (edge, around) = if game == Game::S4 { (EDGE_S4, AROUND_S4) } else { (0, AROUND_S3) };
        let outside = |x: i32, y: i32| x < 0 || y < 0 || x >= i32::from(width) || y >= i32::from(height);
        let out = |v: i32, end: u16| v < edge || v >= i32::from(end) - edge;
        if out(x, width) || out(y, height) || plan.floor.iter().any(|d| outside(x + d.a, y + d.b)) {
            return Err(Obstacle::Edge);
        }
        let corner = (x / STEP * STEP - around, y / STEP * STEP - around);
        let key = Key { state, instead: w.instead, owner: w.owner, tribe: tribe.into(), corner };
        let mut rooms = self.rooms.lock().unwrap_or_else(|e| e.into_inner());
        // those of an older state are of no use any more
        rooms.retain(|r| r.key.state == state);
        let found = rooms.iter().position(|r| r.key == key);
        let mut room = match found {
            Some(n) => rooms.remove(n),
            None => {
                let small = piece(doc, corner, (STEP + 2 * around) as u16, w.instead);
                let land = self.begin(small, w.owner, tribe).ok_or(Obstacle::Tribe)?;
                Room { key, land }
            }
        };
        let at = (x - corner.0, y - corner.1);
        // (the building that goes away has left its marks)
        let free = w.instead.and_then(|n| doc.things().get(n)).map(|t| (i32::from(t.x) - corner.0, i32::from(t.y) - corner.1));
        let done = match &mut room.land {
            Land::S3(s) => ask_s3(s, w.owner - 1, s3_people(tribe).ok_or(Obstacle::Tribe)?, number, at),
            Land::S4(g) => ask_s4(g, w.owner, number, at, &plan, free),
        };
        rooms.push(room);
        if rooms.len() > KEPT {
            rooms.remove(0);
        }
        done
    }

    /// A small match in which nobody does anything yet.
    fn begin(&self, small: Document, owner: u8, tribe: &str) -> Option<Land> {
        let game = small.ground();
        let players = small.info().players.len().max(owner.into());
        let mine: Vec<String> = (1..=players as u8).map(|n| if n == owner { tribe.to_owned() } else { tribes(&small, n)[0].to_owned() }).collect();
        let empty = !small.things().iter().any(|t| t.kind == ThingKind::Building);
        let file = formats::for_playing(&small).map_err(|e| log::warn!("the land around a building: {e}")).ok()?;
        match game {
            Game::S3 => {
                let map = wusel_formats_s3::map::MapFile::parse(file).ok()?;
                let seat = |(n, t): (usize, &String)| Some(load::Seat { people: s3_people(t).unwrap_or(People::Roman), team: n as u8 });
                // (without any building everybody who plays gets a first one)
                let seats = if empty { Vec::new() } else { mine.iter().enumerate().map(seat).collect() };
                let setup = load::Setup { seats, ..Default::default() };
                let (state, _) = load::start(&map, &setup).ok()?;
                Some(Land::S3(Box::new(state)))
            }
            Game::S4 => {
                let map = wusel_formats::map::MapFile::parse(file).ok()?;
                let mut setup = wusel_game::script::GameSetup::from_map(&map);
                // nobody plays, so nobody gets goods to begin with
                setup.slots.iter_mut().for_each(|s| s.kind = 0);
                setup.tribes = mine.iter().map(|t| s4_tribe(t).unwrap_or(0)).collect();
                setup.script = None;
                let g = S4::from_map_with(&map, self.s4.clone()?, setup).ok()?;
                Some(Land::S4(Box::new(g)))
            }
            _ => None,
        }
    }
}

impl Houses for Rulers {
    fn knows(&self, game: Game) -> bool {
        game == Game::S3 || game == Game::S4 && self.s4.is_some()
    }

    fn plan(&self, game: Game, tribe: &str, name: &str) -> Option<Arc<Plan>> {
        let key = (game, tribe.to_owned(), name.to_owned());
        let mut plans = self.plans.lock().unwrap_or_else(|e| e.into_inner());
        plans.entry(key).or_insert_with(|| self.make_plan(game, tribe, name).map(Arc::new)).clone()
    }

    fn look(&self, doc: &Document, state: u64, w: &Wish) -> Result<(), Obstacle> {
        if w.owner == 0 {
            return Err(Obstacle::Nobody);
        }
        if !self.knows(doc.ground()) {
            // without the rules people have to know themselves
            return Ok(());
        }
        let all = tribes(doc, w.owner);
        // a tribe with a number of its own for the building gets that one
        if let [one] = all[..]
            && houses::BUILDERS.contains(&one)
            && houses::builder(w.name).is_some_and(|b| b != one)
        {
            return Err(Obstacle::Tribe);
        }
        all.into_iter().try_for_each(|t| self.ask(doc, state, w, t))
    }
}

// ---- Settlers IV ----

fn s4_tribe(name: &str) -> Option<u8> {
    let number = if name.is_empty() { 0 } else { names::tribe_number(Game::S4, name)? };
    u8::try_from(number).ok()
}

/// The land of a guard house: so many of the nearest places after its own.
fn s4_land(places: usize) -> Vec<Hex> {
    if places == 0 {
        return Vec::new();
    }
    Spiral::get().entries[..=places].iter().map(|e| hex(e.dx.into(), e.dy.into())).collect()
}

fn is_s4_mine(number: u16) -> bool {
    (14..=18).contains(&number)
}

fn ask_s4(g: &mut S4, player: u8, number: u16, at: (i32, i32), plan: &Plan, free: Option<(i32, i32)>) -> Result<(), Obstacle> {
    let at = S4Pos::new(at.0, at.1);
    let places = |list: &[Hex], from: S4Pos| list.iter().map(|d| from.offset(d.a, d.b)).collect::<Vec<_>>();
    // a guard house brings its own land; what was changed for the question goes back afterwards
    let (owners, flags) = (g.world.owner.clone(), g.world.flags.clone());
    if let Some((x, y)) = free {
        for c in [places(&plan.floor, S4Pos::new(x, y)), places(&plan.walls, S4Pos::new(x, y))].concat() {
            if g.world.inside(c) {
                let i = g.world.idx(c);
                if ground::props(g.world.ground[i]) & ground::BLOCKED == 0 {
                    g.world.flags[i] &= !(flag::BUILDING | flag::BLOCKED | flag::REPELLING);
                }
            }
        }
    }
    for c in places(&plan.land, at) {
        if g.world.inside(c) {
            let i = g.world.idx(c);
            if g.world.owner[i] == 0 {
                g.world.owner[i] = player;
            }
        }
    }
    // (a port turns to the water by itself: this one stands there if it is the one that comes out)
    let found = g.check_build(player, building::plain(number), at);
    let done = if found.is_some_and(|f| f.btype == number) { Ok(()) } else { Err(why_s4(g, player, number, at, plan)) };
    (g.world.owner, g.world.flags) = (owners, flags);
    done
}

/// What a person would say first about a place that does not do.
fn why_s4(g: &S4, player: u8, number: u16, at: S4Pos, plan: &Plan) -> Obstacle {
    let w = &g.world;
    let tribe = g.tribe_of(player);
    if g.building_info(tribe, number).is_none() {
        return Obstacle::Tribe;
    }
    let mut cells = vec![w.idx(at)];
    if shore::at_shore(number) {
        // (which points it takes up depends on how it turns)
        if ground::is_water(w.ground[cells[0]]) {
            return Obstacle::Shore;
        }
    } else {
        cells.extend(plan.floor.iter().map(|d| at.offset(d.a, d.b)).filter(|c| w.inside(*c)).map(|c| w.idx(c)));
    }
    if is_s4_mine(number) {
        if cells.iter().any(|&i| !(w.ground[i] == 0x11 || w.ground[i] >> 4 == 2)) {
            return Obstacle::Mountain;
        }
    } else if cells.iter().any(|&i| !folk::builds_on(tribe, w.ground[i] >> 4)) {
        return Obstacle::Ground;
    }
    if cells.iter().any(|&i| w.owner[i] != player && w.owner[i] != 0) {
        return Obstacle::Foreign;
    }
    if cells.iter().any(|&i| w.flags[i] & flag::PLACEMENT != 0) {
        return Obstacle::Taken;
    }
    if cells.iter().any(|&i| w.owner[i] != player) {
        return Obstacle::Nobody;
    }
    match number {
        _ if is_s4_mine(number) => Obstacle::Mountain,
        _ if shore::at_shore(number) => Obstacle::Shore,
        _ => Obstacle::Steep,
    }
}

// ---- Settlers III ----

/// The land of a tower or castle.
fn s3_land(radius: i32) -> Vec<Hex> {
    if radius == 0 {
        return Vec::new();
    }
    // (its places may not be negative everywhere)
    let c = geo::at(100, 100);
    geo::Land::new(c, radius).places().map(|p| hex(i32::from(p.x - c.x), i32::from(p.y - c.y))).collect()
}

fn s3_people(name: &str) -> Option<People> {
    let own = name.strip_prefix("s3:").unwrap_or("");
    match own {
        "" => Some(People::Roman),
        "roman" => Some(People::Roman),
        _ => People::ALL.iter().copied().find(|p| p.name().eq_ignore_ascii_case(own)),
    }
}

/// By the number in the map.
fn s3_kind(number: u16) -> Option<BuildingKind> {
    let number = u8::try_from(number).ok()?;
    match number {
        _ if types::MACHINE_HALLS.contains(&number) => Some(BuildingKind::MachineHall),
        types::POWDER_WORKS => Some(BuildingKind::PowderMaker),
        _ => BuildingKind::from_name(types::building(number)?.name()),
    }
}

/// The question `can_build` answers for somebody's own land. Here the land of nobody does for a
/// guard house, and whoever asks hears what is wrong.
fn ask_s3(s: &State, player: u8, people: People, number: u16, at: (i32, i32)) -> Result<(), Obstacle> {
    let kind = s3_kind(number).ok_or(Obstacle::Tribe)?;
    let b = data::building(people, kind).ok_or(Obstacle::Tribe)?;
    let r = s.read().ok_or(Obstacle::Edge)?;
    let at = geo::at(at.0, at.1);
    let area = || b.area.iter().map(|o| (*o, at.plus(*o)));
    let fits = |(o, p): ((i32, i32), geo::Pos)| b.allowed_ground(o).contains(&r.g.landscape(p));
    if !area().all(fits) {
        return Err(if b.mine { Obstacle::Mountain } else { Obstacle::Ground });
    }
    let owner = |p: geo::Pos| r.partition(r.partition_at(p)).and_then(|home| home.player);
    let owners: Vec<Option<u8>> = area().map(|(_, p)| owner(p)).collect();
    if owners.iter().any(|o| o.is_some_and(|o| o != player)) {
        return Err(Obstacle::Foreign);
    }
    if area().any(|(_, p)| r.g.is_protected(p) || r.g.is_blocked(p) || r.stacks_at(p).next().is_some()) {
        return Err(Obstacle::Taken);
    }
    if !kind.is_military() && owners.iter().any(|o| o.is_none()) {
        return Err(Obstacle::Nobody);
    }
    let around = |o: &(i32, i32)| {
        let p = at.plus(*o);
        !r.g.inside(p) || b.ground.contains(&r.g.landscape(p))
    };
    if b.mine {
        // (beside a house there may be a river or a beach, beside a mine only what it stands on, too)
        return if b.border.iter().all(around) { Ok(()) } else { Err(Obstacle::Mountain) };
    }
    // as much digging as the rules allow
    let heights: Vec<i64> = b.area_at(at).map(|p| i64::from(r.g.height(p))).collect();
    let average = heights.iter().sum::<i64>() / heights.len().max(1) as i64;
    let digging: i64 = heights.iter().map(|h| (h - average).abs()).sum();
    if digging * 3 / 8 > 127 { Err(Obstacle::Steep) } else { Ok(()) }
}
