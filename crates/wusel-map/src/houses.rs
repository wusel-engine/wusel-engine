// SPDX-License-Identifier: GPL-3.0-or-later

//! Buildings that stand on a map from the beginning, in Settlers III and IV: where they can stand,
//! the land guard houses hold, and who is in them.
//!
//! What a building needs is a matter of the rules, and only a match knows them. It answers through
//! [`Houses`]; what the answers mean for the map is done here.

use crate::doc::{Document, Game, Info, Layer, Player, Thing, ThingKind, blocked};
use crate::edit::Editor;
use crate::grid::{Grid, Hex};
use crate::terrain::DEEP;
use crate::names;
use std::collections::HashMap;
use std::sync::Arc;

/// What the rules say about a kind of building. All places are seen from that of the building.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    /// The points it takes up.
    pub floor: Vec<Hex>,
    /// Those nobody can walk over.
    pub walls: Vec<Hex>,
    /// Those that have to be level.
    pub flat: Vec<Hex>,
    pub door: Hex,
    /// The land that belongs to whoever has soldiers inside.
    pub land: Vec<Hex>,
    /// Places for soldiers with swords or spears, and for those with bows.
    pub places: (u8, u8),
}

/// Why a building cannot stand somewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Obstacle {
    /// Too near to the edge of the map.
    Edge,
    /// The tribe does not build this. For a player without a tribe: not every tribe does.
    Tribe,
    /// It belongs at the shore.
    Shore,
    /// It belongs on a mountain.
    Mountain,
    /// Nobody builds on this ground.
    Ground,
    /// Something else is there.
    Taken,
    /// A tree or a stone is too close. (Small ones look as if there was room.)
    Grown,
    /// The land is nobody's.
    Nobody,
    /// The land is another player's.
    Foreign,
    /// The ground is too steep.
    Steep,
}

impl Obstacle {
    pub const ALL: [Obstacle; 10] = {
        use Obstacle::*;
        [Edge, Tribe, Shore, Mountain, Ground, Taken, Grown, Nobody, Foreign, Steep]
    };
}

/// A building somebody would like to have on the map.
#[derive(Debug, Clone, Copy)]
pub struct Wish<'a> {
    /// `s4:bakery`
    pub name: &'a str,
    /// From 1.
    pub owner: u8,
    pub at: usize,
    /// Number of a thing that goes away for it: the same building before it is moved.
    pub instead: Option<usize>,
}

/// The rules of a match, as far as the editor asks for them.
pub trait Houses: Send + Sync {
    /// The rules of this game are at hand.
    fn knows(&self, game: Game) -> bool;

    /// `tribe`: as for a player of the map; empty means that of the game's first. `None`: this
    /// tribe does not have the building, or the rules are not at hand.
    fn plan(&self, game: Game, tribe: &str, name: &str) -> Option<Arc<Plan>>;

    /// Whether the building could be built there as the land is now. Guard houses may stand on
    /// the land of nobody as well. `state`: another number for every state of every map.
    fn look(&self, doc: &Document, state: u64, wish: &Wish) -> Result<(), Obstacle>;
}

/// Tribes a player can have on a map: the one the map says, or all that can be chosen.
pub fn tribes(doc: &Document, owner: u8) -> Vec<&str> {
    let fixed = usize::from(owner).checked_sub(1).and_then(|n| doc.info().players.get(n)).map_or("", |p| &p.tribe);
    match (fixed, doc.ground()) {
        ("", Game::S4) => vec!["s4:roman", "s4:viking", "s4:maya", "s4:trojan"],
        ("", Game::S3) => vec!["s3:roman", "s3:egyptian", "s3:asian", "s3:amazon"],
        (t, _) => vec![t],
    }
}

/// The soldiers a guard house can have, and whether they shoot.
pub fn soldiers(game: Game) -> Vec<(String, bool)> {
    let of = |ids: &[u16], bows: bool| ids.iter().map(|id| (names::thing(game, ThingKind::Settler, *id), bows)).collect::<Vec<_>>();
    match game {
        Game::S4 => [of(&[29, 30, 31], false), of(&[32, 33, 34], true)].concat(),
        Game::S3 => [of(&[5, 32, 35], false), of(&[15, 31, 34], false), of(&[8, 30, 33], true)].concat(),
        _ => Vec::new(),
    }
}

/// What people call by one name and the maps by several: Settlers IV has these once for every
/// direction of the water, Settlers III once for every tribe that has them ([`BUILDERS`]).
pub const FAMILIES: [(&str, &[&str]); 6] = [
    ("s4:port", &["s4:porta", "s4:portb", "s4:portc", "s4:portd", "s4:porte", "s4:portf", "s4:portg", "s4:porth"]),
    (
        "s4:shipyard",
        &["s4:shipyarda", "s4:shipyardb", "s4:shipyardc", "s4:shipyardd", "s4:shipyarde", "s4:shipyardf", "s4:shipyardg", "s4:shipyardh"],
    ),
    ("s3:temple", &["s3:temple_2", "s3:temple_1", "s3:temple_3", "s3:temple_4"]),
    ("s3:big_temple", &["s3:big_temple_2", "s3:big_temple_1", "s3:big_temple_3", "s3:big_temple_4"]),
    ("s3:machine_hall", &["s3:catapult_works", "s3:ballista_works", "s3:cannon_works", "s3:great_gong"]),
    ("s3:sulfurmine", &["s3:sulfurmine", "s3:sulfurmine_2"]),
];

/// Of those of Settlers III.
pub const BUILDERS: [&str; 4] = ["s3:roman", "s3:egyptian", "s3:asian", "s3:amazon"];

/// The names in the map for what people call by one name.
pub fn turned(name: &str) -> Vec<String> {
    match FAMILIES.iter().find(|t| t.0 == name) {
        Some((_, all)) => all.iter().map(|n| n.to_string()).collect(),
        None => vec![name.into()],
    }
}

/// The other way round.
pub fn family(name: &str) -> &str {
    FAMILIES.iter().find(|t| t.1.contains(&name)).map_or(name, |t| t.0)
}

/// The tribe whose number this is, if every tribe has another one for the same building.
pub fn builder(name: &str) -> Option<&'static str> {
    let (_, all) = FAMILIES.iter().find(|t| t.0.starts_with("s3:") && t.1.contains(&name))?;
    let n = all.iter().position(|n| *n == name)?;
    // (the first two do not dig for sulfur)
    BUILDERS.get(n + BUILDERS.len() - all.len()).copied()
}

/// The number this tribe has for the same building, if that depends on the tribe.
fn of_builder(name: &str, tribe: &str) -> Option<String> {
    builder(name)?;
    turned(family(name)).into_iter().find(|n| builder(n) == Some(tribe))
}

/// A square of the map with its corner at a place, for rules that only look nearby: the ground,
/// buildings, goods and players' tribes. Where the map has ended there is the open sea.
pub fn piece(doc: &Document, corner: (i32, i32), side: u16, instead: Option<usize>) -> Document {
    let mut out = Document::blank(doc.ground, doc.landscape, side, side);
    let (w, h, size) = (i32::from(doc.w), i32::from(doc.h), i32::from(side));
    // columns of the map in every row, and where they go
    let (from, to) = (corner.0.max(0), (corner.0 + size).min(w));
    for (n, layer) in doc.layers.iter().enumerate() {
        let beyond = match n {
            _ if n == Layer::Ground as usize => DEEP,
            _ if n == Layer::Blocked as usize => blocked::WALK,
            _ => 0,
        };
        if layer.is_empty() && beyond == 0 {
            continue;
        }
        let mut new = vec![beyond; usize::from(side) * usize::from(side)];
        for y in 0..size {
            let row = corner.1 + y;
            if from >= to || !(0..h).contains(&row) {
                continue;
            }
            let start = (y * size + from - corner.0) as usize;
            let cells = start..start + (to - from) as usize;
            match layer.get((row * w + from) as usize..(row * w + to) as usize) {
                Some(values) => new[cells].copy_from_slice(values),
                None => new[cells].fill(0),
            }
        }
        out.layers[n] = new;
    }
    out.terrains.clone_from(&doc.terrains);
    out.names.clone_from(&doc.names);
    let near = |t: &Thing| {
        let (x, y) = (i32::from(t.x) - corner.0, i32::from(t.y) - corner.1);
        let inside = (0..size).contains(&x) && (0..size).contains(&y) && matches!(t.kind, ThingKind::Building | ThingKind::Goods);
        inside.then(|| Thing { x: x as u16, y: y as u16, ..t.clone() })
    };
    out.things = doc.things.iter().enumerate().filter(|t| Some(t.0) != instead).filter_map(|t| near(t.1)).collect();
    let players = doc.info.players.iter().map(|p| Player { tribe: p.tribe.clone(), ..Player::default() }).collect();
    out.info = Info { players, ..Info::default() };
    out
}

/// How many steps the land of a guard house goes at most.
fn span(plan: &Plan) -> i32 {
    plan.land.iter().map(|d| d.steps()).max().unwrap_or(0)
}

fn points(grid: &Grid, at: usize, places: &[Hex]) -> Vec<usize> {
    let p = grid.hex(at);
    places.iter().filter_map(|d| grid.at(p + *d)).collect()
}

/// A guard house with soldiers: its place, and what the rules say about it.
type Held = (usize, Arc<Plan>);

fn holds(doc: &Document, houses: &dyn Houses, grid: &Grid, t: &Thing) -> Option<Held> {
    if t.kind != ThingKind::Building || t.amount == 0 {
        return None;
    }
    let tribe = tribes(doc, t.owner).first().copied().unwrap_or("").to_owned();
    let plan = houses.plan(doc.ground(), &tribe, doc.names().get(t.name))?;
    Some((grid.index(t.x, t.y)?, plan)).filter(|h| !h.1.land.is_empty())
}

/// The plan of a building of the map.
pub fn plan_of(doc: &Document, houses: &dyn Houses, t: &Thing) -> Option<Arc<Plan>> {
    let name = doc.names().get(t.name);
    tribes(doc, t.owner).into_iter().find_map(|tribe| houses.plan(doc.ground(), tribe, name))
}

/// The points a building of the map takes up; its own place if the rules do not know it.
pub fn floor_of(doc: &Document, houses: &dyn Houses, t: &Thing) -> Vec<usize> {
    let grid = doc.grid();
    let Some(at) = grid.index(t.x, t.y) else { return Vec::new() };
    let mut floor = plan_of(doc, houses, t).map(|p| points(&grid, at, &p.floor)).unwrap_or_default();
    floor.push(at);
    floor
}

impl Editor {
    /// The name of the building that can stand there: of a port the one with the water on the
    /// right side, of a temple that of the player's tribe.
    pub fn house_for(&self, houses: &dyn Houses, state: u64, wish: &Wish) -> Result<String, Obstacle> {
        if wish.owner == 0 {
            return Err(Obstacle::Nobody);
        }
        let mut why = Obstacle::Tribe;
        for name in turned(wish.name) {
            match houses.look(self.doc(), state, &Wish { name: &name, ..*wish }) {
                Ok(()) => return Ok(name),
                // a shore that lies the other way says little, and the number of another tribe nothing
                Err(e) if why == Obstacle::Tribe || !matches!(e, Obstacle::Shore | Obstacle::Tribe) => why = e,
                Err(_) => {}
            }
        }
        Err(if why == Obstacle::Taken { self.in_the_way(houses, wish) } else { why })
    }

    /// Whether it is a building or only something that grows there that takes the place.
    fn in_the_way(&self, houses: &dyn Houses, wish: &Wish) -> Obstacle {
        let (doc, grid) = (self.doc(), self.grid());
        let tribe = tribes(doc, wish.owner).first().copied().unwrap_or("").to_owned();
        let name = turned(wish.name).swap_remove(0);
        let mut floor = houses.plan(doc.ground(), &tribe, &name).map(|p| points(grid, wish.at, &p.floor)).unwrap_or_default();
        floor.push(wish.at);
        if floor.iter().any(|i| doc.get(Layer::Blocked, *i) & blocked::BUILDING != 0) {
            return Obstacle::Taken;
        }
        let feet = crate::tidy::footprints(doc);
        let far = crate::tidy::reach(&feet);
        let grown = |i: &usize| {
            grid.around(*i, far).into_iter().any(|o| {
                let foot = feet.get(doc.get(Layer::Object, o) as usize).copied().unwrap_or_default();
                foot.walk.max(foot.build).is_some_and(|r| grid.distance(*i, o) <= r.into())
            })
        };
        if floor.iter().any(grown) { Obstacle::Grown } else { Obstacle::Taken }
    }

    /// Puts a building down where the rules allow it, on ground that is made level for it, and
    /// its images as far as they can stand. Guard houses take the land of nobody around them. How
    /// many there are now.
    pub fn build(&mut self, houses: &dyn Houses, state: u64, wish: &Wish, thing: &Thing) -> Result<usize, Obstacle> {
        let grid = *self.grid();
        let parts = self.images().parts();
        let mut new: Vec<(String, u8, usize, Arc<Plan>)> = Vec::new();
        let mut taken: Vec<usize> = Vec::new();
        // only the building itself moves
        let all = if wish.instead.is_some() { vec![(wish.at, 0)] } else { self.images().of(&grid, wish.at) };
        for (n, (at, turn)) in all.into_iter().enumerate() {
            let owner = image_owner(wish.owner, turn, parts);
            let instead = wish.instead;
            let done = self.house_for(houses, state, &Wish { owner, at, instead, ..*wish });
            let plan = done.and_then(|name| {
                let tribe = tribes(self.doc(), owner).first().copied().unwrap_or("").to_owned();
                let plan = houses.plan(self.doc().ground(), &tribe, &name).ok_or(Obstacle::Tribe)?;
                let floor = points(&grid, at, &plan.floor);
                if floor.iter().any(|i| taken.contains(i)) {
                    return Err(Obstacle::Taken);
                }
                taken.extend(floor);
                Ok((name, owner, at, plan))
            });
            match plan {
                Ok(p) => new.push(p),
                Err(why) if n == 0 => return Err(why),
                Err(_) => {}
            }
        }
        let count = new.len();
        self.step(if wish.instead.is_some() { "move" } else { "place" }, |e| {
            if let Some(n) = wish.instead {
                e.clear_out(houses, n);
            }
            for (name, owner, at, plan) in new {
                let Ok(name) = e.name(&name) else { continue };
                let (x, y) = grid.xy(at);
                let mark = e.mark();
                let level = points(&grid, at, &plan.flat);
                let height = e.average(&level);
                e.set_heights(&level.iter().map(|i| (*i, height)).collect::<Vec<_>>());
                // what grows there has to go, also on a map that was not made here
                points(&grid, at, &plan.floor).into_iter().for_each(|i| e.set(Layer::Object, i, 0));
                e.tidy(mark);
                e.mark_floor(at, &plan, true);
                let new = Thing { kind: ThingKind::Building, name, x, y, owner, ..thing.clone() };
                match wish.instead {
                    // (it keeps its number, so whoever has chosen it still has, also after an undo)
                    Some(n) => e.set_thing(n, new),
                    // a place on the map and a name: this cannot fail
                    None => _ = e.add_thing(new),
                }
                if thing.amount > 0 {
                    e.take_land(at, owner, &plan);
                }
            }
        });
        Ok(count)
    }

    /// Takes a building off the map, with the land that only it has held.
    pub fn pull_down(&mut self, houses: &dyn Houses, n: usize) {
        self.step("remove", |e| {
            e.clear_out(houses, n);
            e.remove_thing(n);
        });
    }

    /// Everybody leaves a building: the ground under it is free, and the land that only it has held.
    fn clear_out(&mut self, houses: &dyn Houses, n: usize) {
        let Some(t) = self.doc().things().get(n).cloned() else { return };
        let grid = *self.grid();
        let held = holds(self.doc(), houses, &grid, &t);
        let plan = plan_of(self.doc(), houses, &t);
        self.step("remove", |e| {
            e.set_thing(n, Thing { amount: 0, ..t.clone() });
            if let (Some(plan), Some(at)) = (&plan, grid.index(t.x, t.y)) {
                e.mark_floor(at, plan, false);
            }
            if let Some((at, plan)) = held {
                e.leave_land(houses, at, t.owner, &plan);
            }
        });
    }

    /// Other soldiers for a building. With the last one goes the land, and with the first it comes.
    pub fn man(&mut self, houses: &dyn Houses, n: usize, garrison: Vec<(u16, u8)>) {
        let Some(old) = self.doc().things().get(n).cloned() else { return };
        let manned = garrison.iter().any(|g| g.1 > 0);
        let garrison = garrison.into_iter().filter(|g| g.1 > 0).collect();
        self.settle(houses, n, Thing { amount: manned.into(), garrison, ..old });
    }

    /// Puts another thing in the place of one, which stands where it stood: the land follows.
    pub fn settle(&mut self, houses: &dyn Houses, n: usize, mut new: Thing) {
        let grid = *self.grid();
        let Some(old) = self.doc().things().get(n).cloned() else { return };
        let own = of_builder(self.doc().names().get(new.name), tribes(self.doc(), new.owner)[0]);
        if let Some(Ok(name)) = own.filter(|_| old.owner != new.owner && new.kind == ThingKind::Building).map(|n| self.name(&n)) {
            new.name = name;
        }
        let before = holds(self.doc(), houses, &grid, &old);
        self.step("change", |e| {
            e.set_thing(n, new.clone());
            let after = holds(e.doc(), houses, &grid, &new);
            if before == after && old.owner == new.owner {
                return;
            }
            if let Some((at, plan)) = before {
                e.leave_land(houses, at, old.owner, &plan);
            }
            if let Some((at, plan)) = after {
                e.take_land(at, new.owner, &plan);
            }
            // whoever gets a building gets the ground under it
            if old.owner != new.owner && new.kind == ThingKind::Building {
                let floor = floor_of(e.doc(), houses, &new);
                floor.into_iter().filter(|i| e.doc().get(Layer::Owner, *i) == old.owner.into()).collect::<Vec<_>>().into_iter().for_each(|i| e.set(Layer::Owner, i, new.owner.into()));
            }
        });
    }

    /// The land of nobody around a guard house becomes a player's.
    fn take_land(&mut self, at: usize, owner: u8, plan: &Plan) {
        let free = |e: &Editor, i: usize| e.doc().get(Layer::Owner, i) == 0 && !e.doc().is_water(i);
        let land: Vec<usize> = points(self.grid(), at, &plan.land).into_iter().filter(|i| free(self, *i)).collect();
        self.step("owner", |e| land.into_iter().for_each(|i| e.set(Layer::Owner, i, owner.into())));
    }

    /// And that of a guard house which is not there any more nobody's, unless others hold it.
    fn leave_land(&mut self, houses: &dyn Houses, at: usize, owner: u8, plan: &Plan) {
        let grid = *self.grid();
        let doc = self.doc();
        // two players' guard houses may stand near each other: the nearer one takes over
        let mut heirs: HashMap<usize, (bool, i32, u8)> = HashMap::new();
        for t in doc.things() {
            let Some((there, other)) = holds(doc, houses, &grid, t).filter(|h| grid.distance(h.0, at) <= span(plan) + span(&h.1)) else { continue };
            for i in points(&grid, there, &other.land) {
                // (what the player has with another one stays)
                let new = (t.owner != owner, grid.distance(there, i), t.owner);
                let old = heirs.entry(i).or_insert(new);
                *old = new.min(*old);
            }
        }
        let land = points(&grid, at, &plan.land).into_iter().filter(|i| doc.get(Layer::Owner, *i) == owner.into());
        let new: Vec<(usize, u16)> = land.map(|i| (i, heirs.get(&i).map_or(0, |h| h.2.into()))).collect();
        new.into_iter().for_each(|(i, v)| self.set(Layer::Owner, i, v));
    }

    /// Notes in the map that a building stands there, or that none does any more.
    fn mark_floor(&mut self, at: usize, plan: &Plan, stands: bool) {
        let grid = *self.grid();
        let (floor, walls) = (points(&grid, at, &plan.floor), points(&grid, at, &plan.walls));
        for (list, bit) in [(&floor, blocked::BUILDING), (&walls, blocked::WALK)] {
            for &i in list {
                let old = self.doc().get(Layer::Blocked, i);
                self.set(Layer::Blocked, i, if stands { old | bit } else { old & !bit });
            }
        }
        if !stands {
            // the ground and the trees around have something to say as well
            self.block([floor, walls].concat());
        }
    }
}

/// Whose the images of a player's things are.
pub(crate) fn image_owner(owner: u8, turn: usize, parts: usize) -> u8 {
    match usize::from(owner).checked_sub(1) {
        // (there may be more images than numbers for players)
        Some(p) => Some(p / parts * parts + (p % parts + turn) % parts + 1).filter(|n| *n <= crate::doc::MAX_PLAYERS).map_or(0, |n| n as u8),
        None => 0,
    }
}

/// What is wrong with the buildings of a map, by number of the thing.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Troubles {
    /// In the water, or two in one place.
    pub misplaced: Vec<usize>,
    /// Not on the land of their player.
    pub homeless: Vec<usize>,
    /// Guard houses without soldiers.
    pub empty: Vec<usize>,
    /// Their player's tribe does not build them.
    pub strange: Vec<usize>,
}

pub fn troubles(doc: &Document, houses: &dyn Houses) -> Troubles {
    let mut out = Troubles::default();
    if !doc.ground().has_rings() {
        return out;
    }
    let grid = doc.grid();
    let mut floors: std::collections::HashSet<usize> = Default::default();
    let buildings = doc.things().iter().enumerate().filter(|t| t.1.kind == ThingKind::Building);
    for (n, t) in buildings {
        let name = doc.names().get(t.name);
        let Some(at) = grid.index(t.x, t.y) else { continue };
        let plans: Vec<_> = tribes(doc, t.owner).into_iter().map(|tribe| houses.plan(doc.ground(), tribe, name)).collect();
        // (names from elsewhere, or no rules at hand: nothing is known)
        let Some(plan) = plans.iter().flatten().next() else {
            if names::thing_number(doc.ground(), t.kind, name).is_some() && houses.knows(doc.ground()) {
                out.strange.push(n);
            }
            continue;
        };
        if plans.iter().any(|p| p.is_none()) {
            out.strange.push(n);
        }
        let floor = points(&grid, at, &plan.floor);
        let shore = ["s4:port", "s4:shipyard", "s3:dockyard", "s3:harbor"].contains(&family(name));
        let wet = !shore && floor.iter().any(|i| doc.is_water(*i));
        if wet || floor.iter().any(|i| floors.contains(i)) {
            out.misplaced.push(n);
        }
        floors.extend(floor);
        if usize::from(t.owner) <= doc.info().players.len() && !doc.is_water(at) && doc.get(Layer::Owner, at) != u16::from(t.owner) {
            out.homeless.push(n);
        }
        if !plan.land.is_empty() && (t.amount == 0 || t.garrison.iter().all(|g| g.1 == 0)) {
            out.empty.push(n);
        }
    }
    out
}

impl Editor {
    /// One simple soldier for every guard house that has none.
    pub(crate) fn man_all(&mut self, houses: &dyn Houses) {
        let Some((name, _)) = soldiers(self.doc().ground()).into_iter().next() else { return };
        for n in troubles(self.doc(), houses).empty {
            if let Ok(name) = self.name(&name) {
                self.man(houses, n, vec![(name, 1)]);
            }
        }
    }

    /// Land for every building that has none: guard houses first, then a little around the others.
    pub(crate) fn settle_all(&mut self, houses: &dyn Houses) {
        let grid = *self.grid();
        let all: Vec<Thing> = self.doc().things().to_vec();
        for t in &all {
            if let Some((at, plan)) = holds(self.doc(), houses, &grid, t) {
                self.take_land(at, t.owner, &plan);
            }
        }
        for n in troubles(self.doc(), houses).homeless {
            let t = &all[n];
            if let (Some(at), Some(plan)) = (grid.index(t.x, t.y), plan_of(self.doc(), houses, t)) {
                let mut land = points(&grid, at, &plan.floor);
                land.push(at);
                land.into_iter().filter(|i| !self.doc().is_water(*i)).collect::<Vec<_>>().into_iter().for_each(|i| self.set(Layer::Owner, i, t.owner.into()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families() {
        for (name, all) in FAMILIES {
            assert_eq!(turned(name), all);
            for one in all {
                assert_eq!(family(one), name);
                let game = if name.starts_with("s4:") { Game::S4 } else { Game::S3 };
                assert!(names::thing_number(game, ThingKind::Building, one).is_some(), "{one}");
            }
        }
        assert_eq!((family("s4:bakery"), turned("s4:bakery")), ("s4:bakery", vec!["s4:bakery".to_string()]));
        let of = ["s3:temple_1", "s3:big_temple_2", "s3:cannon_works", "s3:sulfurmine", "s3:sulfurmine_2", "s3:tower", "s4:porta"];
        let whose = [Some("s3:egyptian"), Some("s3:roman"), Some("s3:asian"), Some("s3:asian"), Some("s3:amazon"), None, None];
        assert_eq!(of.map(builder), whose);
        assert_eq!(of_builder("s3:temple_1", "s3:asian").as_deref(), Some("s3:temple_3"));
        assert_eq!((of_builder("s3:sulfurmine", "s3:roman"), of_builder("s3:tower", "s3:roman")), (None, None));
    }
}
