// SPDX-License-Identifier: GPL-3.0-or-later

//! Finds what keeps a map from being played, or from being played well, and
//! repairs what can be repaired.
//!
//! Errors are for refusing a map in online play; a map with errors can still
//! be saved and tried alone. What to look for comes from the manuals of the
//! games' editors and from the list of JSettlers' map creator. The limits are
//! set so that the maps that come with the games have no errors.

use crate::doc::{Document, Game, Info, Layer, Mode, Resource, ThingKind, slot};
use crate::edit::Editor;
use crate::houses::{self, Houses};
use crate::land::Lands;
use crate::names::ObjectKind;
use crate::terrain::{Kind, Table, kinds};
use crate::sites::{Rules, site};
use crate::{heights, rings, tidy, wl};

/// Free points a start needs nearby.
pub const START_ROOM: usize = 70;
/// How far away these may be.
const ROOM_REACH: u16 = 8;
/// Steps between two starts.
pub const START_DISTANCE: i32 = 50;
/// The same for the smaller maps of Settlers II, where a headquarters owns
/// the land up to nine steps away.
pub const START_DISTANCE_S2: i32 = 18;
/// Steps two starts of a game should lie apart at least.
pub fn start_distance(ground: Game) -> i32 {
    match ground {
        Game::S3 | Game::S4 => START_DISTANCE,
        Game::S1 | Game::S2 => START_DISTANCE_S2,
        Game::Widelands => wl::START_DISTANCE,
    }
}

/// The original of Settlers IV allows no more islands.
pub const MOST_LANDS: usize = 1024;
/// The longest side of its maps, which are all square.
const ORIGINAL_SIDE: u16 = 1024;
/// Places listed per problem.
const PLACES: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Not for online play.
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fault {
    // the ground
    /// Nobody can walk anywhere.
    NoLand,
    /// More islands than the original allows.
    ManyLands,
    /// Terrain numbers the game does not have.
    UnknownTerrain,
    /// People can walk along the edge of the map.
    OpenEdge,
    /// Terrains next to each other for which there is no picture between.
    Neighbours,
    Steep,
    /// Water that does not lie at height 0.
    HighWater,
    /// Trees, stones and the like where they cannot be.
    Objects,
    Resources,
    /// Places for ports where none can be built.
    Ports,

    // things
    /// Buildings or settlers of players that do not exist.
    ThingsOfNobody,
    /// Settlers or goods in the water.
    ThingsInWater,
    /// Buildings in the water, or two in one place.
    HousesMisplaced,
    /// Buildings outside of their player's land.
    HousesHomeless,
    /// Guard houses without soldiers.
    HousesEmpty,
    /// Buildings the player's tribe does not have.
    HousesStrange,

    // players
    NoPlayers,
    /// More players than the game's own map files can hold.
    ManyPlayers,
    /// The player has neither a start nor buildings or settlers.
    NoStart(u8),
    /// The first number is the player.
    StartGround(u8),
    /// Not enough room to build.
    StartRoom(u8),
    /// Two starts too near to each other.
    StartsClose(u8, u8),
    /// A place for a computer player that is not on the land of the others.
    ComputerAlone(u8),
    /// Some players begin with their own buildings, others do not.
    MixedStarts,
    /// The first place is not for a person.
    FirstNotHuman,
    /// More than one Dark Tribe.
    DarkTribes,

    // what a good map has
    NoTrees,
    NoStones,
    Missing(Resource),
    NoRiver,
    NoText,
    /// A mission without a script or other rules for winning.
    NoRules,
}

/// Something [`Editor::repair`] can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fix {
    /// Fills in the terrains between, puts deep water at the edge.
    Ground,
    /// Levels steep places and water.
    Heights,
    /// Removes what does not fit the ground.
    Objects,
    Resources,
    Ports,
    Things,
    /// Moves the start to the nearest good place.
    Start(u8),
    /// Makes the first place one for a person.
    FirstHuman,
    /// Land for the buildings, and soldiers for the guard houses: only [`Editor::repair_with`].
    Land,
    Soldiers,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub fault: Fault,
    pub severity: Severity,
    /// How many points or things are concerned.
    pub count: usize,
    /// Where the first ones are, for jumping there.
    pub places: Vec<(u16, u16)>,
    pub fix: Option<Fix>,
}

impl std::fmt::Display for Problem {
    /// In English; the engine has its own texts for the player's language.
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let n = self.count;
        match self.fault {
            Fault::NoLand => write!(f, "there is no land"),
            Fault::ManyLands => write!(f, "{n} islands, more than {MOST_LANDS}"),
            Fault::UnknownTerrain => write!(f, "{n} points with a terrain the game does not have"),
            Fault::OpenEdge => write!(f, "{n} points at the edge of the map are not blocked"),
            Fault::Neighbours => write!(f, "{n} points whose terrain does not fit the next one"),
            Fault::Steep => write!(f, "{n} points are too steep"),
            Fault::HighWater => write!(f, "{n} points of water are not at height 0"),
            Fault::Objects => write!(f, "{n} objects on ground where they cannot be"),
            Fault::Resources => write!(f, "{n} points with resources that cannot be there"),
            Fault::Ports => write!(f, "{n} places for ports where none can be built"),
            Fault::ThingsOfNobody => write!(f, "{n} buildings or settlers of players that do not exist"),
            Fault::ThingsInWater => write!(f, "{n} settlers or goods in the water"),
            Fault::HousesMisplaced => write!(f, "{n} buildings in the water or on top of each other"),
            Fault::HousesHomeless => write!(f, "{n} buildings outside of their player's land"),
            Fault::HousesEmpty => write!(f, "{n} guard houses without soldiers"),
            Fault::HousesStrange => write!(f, "{n} buildings the player's tribe does not have"),
            Fault::NoPlayers => write!(f, "there are no players"),
            Fault::ManyPlayers => write!(f, "{n} players, more than the game's own maps can have"),
            Fault::NoStart(p) => write!(f, "player {} has no start", p + 1),
            Fault::StartGround(p) => write!(f, "nothing can be built at the start of player {}", p + 1),
            Fault::StartRoom(p) => write!(f, "only {n} free points at the start of player {}", p + 1),
            Fault::StartsClose(a, b) => {
                write!(f, "only {n} steps between the starts of players {} and {}", a + 1, b + 1)
            }
            Fault::ComputerAlone(p) => write!(f, "computer player {} is on another island", p + 1),
            Fault::MixedStarts => write!(f, "{n} players have no buildings or settlers, but others do"),
            Fault::FirstNotHuman => write!(f, "the first place is not for a person"),
            Fault::DarkTribes => write!(f, "{n} players are the Dark Tribe"),
            Fault::NoTrees => write!(f, "there are no trees"),
            Fault::NoStones => write!(f, "there are no stones"),
            Fault::Missing(r) => write!(f, "there is no {}", format!("{r:?}").to_lowercase()),
            Fault::NoRiver => write!(f, "there is no river"),
            Fault::NoText => write!(f, "there is no description"),
            Fault::NoRules => write!(f, "the mission has no script or victory conditions"),
        }
    }
}

struct Check<'a> {
    doc: &'a Document,
    out: Vec<Problem>,
}

/// All problems, errors first.
pub fn check(doc: &Document) -> Vec<Problem> {
    check_with(doc, None)
}

/// The same with a look at the buildings, for which the rules of a match are needed.
pub fn check_with(doc: &Document, houses: Option<&dyn Houses>) -> Vec<Problem> {
    let mut c = Check { doc, out: Vec::new() };
    c.ground();
    c.things();
    if let Some(h) = houses {
        c.houses(h);
    }
    c.players();
    c.contents();
    c.out.sort_by_key(|p| p.severity);
    c.out
}

/// Whether the map may be played online.
pub fn is_playable(problems: &[Problem]) -> bool {
    problems.iter().all(|p| p.severity != Severity::Error)
}

/// Whether a player begins with buildings or settlers of their own.
fn has_own(doc: &Document, player: usize) -> bool {
    let own = |k| matches!(k, ThingKind::Building | ThingKind::Settler);
    doc.things().iter().any(|t| t.owner as usize == player + 1 && own(t.kind))
}

/// Free building land near a start.
fn room(doc: &Document, at: usize) -> usize {
    let grid = doc.grid();
    let ground = kinds(doc);
    let good = |i: usize| {
        let kind = ground.get(doc.get(Layer::Ground, i) as usize).copied().flatten();
        kind.is_some_and(|k| !k.is_blocked() && k != Kind::Mountain)
            && doc.get(Layer::Blocked, i) & crate::doc::blocked::WALK == 0
    };
    grid.around(at, ROOM_REACH as i32).into_iter().filter(|&i| good(i)).count()
}

/// Whether a player can begin there.
pub fn start_fits(doc: &Document, at: usize) -> Option<bool> {
    if doc.ground().has_rings() {
        let kind = crate::terrain::kind(doc.ground(), doc.landscape(), doc.get(Layer::Ground, at))?;
        // beaches do as well: shipped maps have starts there
        let good = !kind.is_blocked() && !matches!(kind, Kind::River | Kind::Mountain);
        Some(good && doc.get(Layer::Blocked, at) & crate::doc::blocked::WALK == 0)
    } else {
        let grid = doc.grid();
        Some(Rules::of(doc, &grid)?.place(at) == site::CASTLE)
    }
}

impl Check<'_> {
    fn add(&mut self, severity: Severity, fault: Fault, count: usize, places: Vec<(u16, u16)>, fix: Option<Fix>) {
        if count > 0 {
            self.out.push(Problem { fault, severity, count, places, fix });
        }
    }

    fn at(&mut self, severity: Severity, fault: Fault, points: &[usize], fix: Option<Fix>) {
        let grid = self.doc.grid();
        let places = points.iter().take(PLACES).map(|&i| grid.xy(i)).collect();
        self.add(severity, fault, points.len(), places, fix);
    }

    fn all_where(&mut self, severity: Severity, fault: Fault, fix: Option<Fix>, bad: impl Fn(usize) -> bool) {
        let points: Vec<usize> = (0..self.doc.cells()).filter(|&i| bad(i)).collect();
        self.at(severity, fault, &points, fix);
    }

    fn ground(&mut self) {
        use Severity::{Error, Warning};
        let doc = self.doc;
        let grid = doc.grid();
        let ground = kinds(doc);
        let kind = |i: usize| ground.get(doc.get(Layer::Ground, i) as usize).copied().flatten();
        let lands = Lands::of(doc);
        if lands.sizes.is_empty() {
            self.add(Error, Fault::NoLand, 1, Vec::new(), None);
        }
        if doc.ground() == Game::S4 && lands.sizes.len() > MOST_LANDS {
            // (larger land is only for this engine, which has numbers for all of them)
            let of_original = doc.w == doc.h && doc.w <= ORIGINAL_SIDE;
            self.add(if of_original { Error } else { Warning }, Fault::ManyLands, lands.sizes.len(), Vec::new(), None);
        }
        let second = doc.ground().has_triangles();
        let kind2 = |i: usize| ground.get(doc.get(Layer::Ground2, i) as usize).copied().flatten();
        let unknown = |i: usize| kind(i).is_none() || second && kind2(i).is_none();
        let fix = (!second).then_some(Fix::Ground);
        // (in Widelands an add-on may bring them)
        let severity = if doc.ground() == Game::Widelands { Warning } else { Error };
        self.all_where(severity, Fault::UnknownTerrain, fix, unknown);
        if doc.ground() == Game::S1 {
            let high = |i: usize| heights::is_pinned(doc, i) && doc.get(Layer::Height, i) != 0;
            self.all_where(Warning, Fault::HighWater, Some(Fix::Heights), high);
        }
        if let Some(Rules::Widelands(rules)) = Rules::of(doc, &grid) {
            let useless = |i: usize| doc.get(Layer::Harbour, i) != 0 && !rules.is_port(i);
            self.all_where(Warning, Fault::Ports, Some(Fix::Ports), useless);
        }
        if let Some(table) = Table::of(doc.ground()) {
            let open = |i: usize| grid.on_border(i) && kind(i).is_some_and(|k| !k.is_blocked());
            self.all_where(Error, Fault::OpenEdge, Some(Fix::Ground), open);
            let misfits = rings::misfits(&grid, table, &doc.full_layer(Layer::Ground));
            self.at(Warning, Fault::Neighbours, &misfits, Some(Fix::Ground));
            let high = |i: usize| heights::is_pinned(doc, i) && doc.get(Layer::Height, i) != 0;
            self.all_where(Warning, Fault::HighWater, Some(Fix::Heights), high);
        }
        self.at(Warning, Fault::Steep, &heights::too_steep(doc), Some(Fix::Heights));
        self.at(Warning, Fault::Objects, &unfit_objects(doc), Some(Fix::Objects));
        self.at(Warning, Fault::Resources, &unfit_resources(doc), Some(Fix::Resources));
    }

    fn things(&mut self) {
        let doc = self.doc;
        let grid = doc.grid();
        let place = |list: Vec<usize>| -> Vec<usize> {
            let things = list.into_iter().map(|n| &doc.things()[n]);
            things.filter_map(|t| grid.index(t.x, t.y)).collect()
        };
        let (nobody, water) = bad_things(doc);
        self.at(Severity::Error, Fault::ThingsOfNobody, &place(nobody), Some(Fix::Things));
        self.at(Severity::Warning, Fault::ThingsInWater, &place(water), Some(Fix::Things));
    }

    fn houses(&mut self, houses: &dyn Houses) {
        let doc = self.doc;
        let grid = doc.grid();
        let t = houses::troubles(doc, houses);
        for (fault, list, fix) in [
            (Fault::HousesMisplaced, t.misplaced, None),
            (Fault::HousesHomeless, t.homeless, Some(Fix::Land)),
            (Fault::HousesEmpty, t.empty, Some(Fix::Soldiers)),
            (Fault::HousesStrange, t.strange, None),
        ] {
            let places: Vec<usize> = list.into_iter().map(|n| &doc.things()[n]).filter_map(|t| grid.index(t.x, t.y)).collect();
            self.at(Severity::Warning, fault, &places, fix);
        }
    }

    fn players(&mut self) {
        use Severity::{Error, Warning};
        let doc = self.doc;
        let grid = doc.grid();
        let info: &Info = doc.info();
        let players = &info.players;
        // Missions follow their own script: players may appear later.
        let mission = info.mode == Mode::Mission;
        let severe = if mission { Warning } else { Error };
        if players.is_empty() {
            self.add(Error, Fault::NoPlayers, 1, Vec::new(), None);
            return;
        }
        let most = match doc.ground() {
            Game::S4 => 8,
            Game::S3 => 20,
            Game::S2 => 7,
            // (it has no files with maps)
            Game::S1 => crate::doc::MAX_PLAYERS,
            Game::Widelands => 8,
        };
        if players.len() > most {
            self.add(Warning, Fault::ManyPlayers, players.len(), Vec::new(), None);
        }
        let own: Vec<bool> = (0..players.len()).map(|p| has_own(doc, p)).collect();
        let starts: Vec<Option<usize>> =
            players.iter().map(|p| p.start.and_then(|(x, y)| grid.index(x, y))).collect();
        for p in (0..players.len()).filter(|&p| !own[p]) {
            let n = p as u8;
            let Some(at) = starts[p] else {
                // whoever has no place in Settlers I looks for one when the match begins
                if doc.ground() == Game::S1 {
                    continue;
                }
                self.add(severe, Fault::NoStart(n), 1, Vec::new(), None);
                continue;
            };
            if start_fits(doc, at) == Some(false) {
                // (Widelands puts the headquarters down all the same)
                let severe = if doc.ground() == Game::Widelands { Warning } else { severe };
                self.at(severe, Fault::StartGround(n), &[at], Some(Fix::Start(n)));
            } else if doc.ground().has_rings() {
                let room = room(doc, at);
                if room < START_ROOM {
                    self.add(Warning, Fault::StartRoom(n), room.max(1), vec![grid.xy(at)], Some(Fix::Start(n)));
                }
            }
        }
        let least = start_distance(doc.ground());
        for a in 0..players.len() {
            for b in a + 1..players.len() {
                let (Some(i), Some(j)) = (starts[a], starts[b]) else { continue };
                let d = grid.distance(i, j);
                if d < least && !own[a] && !own[b] {
                    let severity = if d < least / 2 { severe } else { Warning };
                    let places = vec![grid.xy(i), grid.xy(j)];
                    self.add(severity, Fault::StartsClose(a as u8, b as u8), d.max(1) as usize, places, None);
                }
            }
        }
        let without = own.iter().filter(|&&o| !o).count();
        if without < own.len() && !mission {
            self.add(Warning, Fault::MixedStarts, without, Vec::new(), None);
        }
        self.places(&starts, &own);
        let dark = players.iter().filter(|p| p.tribe == "s4:dark").count();
        if dark > 1 {
            self.add(severe, Fault::DarkTribes, dark, Vec::new(), None);
        }
    }

    /// Who can take which place in the lobby.
    fn places(&mut self, starts: &[Option<usize>], own: &[bool]) {
        let doc = self.doc;
        let setups = &doc.info().setups;
        let first = setups.iter().filter(|s| s.places.first().is_some_and(|p| p.1 == slot::COMPUTER)).count();
        self.add(Severity::Error, Fault::FirstNotHuman, first, Vec::new(), Some(Fix::FirstHuman));
        let computer = |p: usize| setups.iter().any(|s| s.places.get(p).is_some_and(|p| p.1 == slot::COMPUTER));
        if !(0..starts.len()).any(computer) {
            return;
        }
        let lands = Lands::of(doc);
        let land = |p: usize| starts[p].map(|i| lands.number[i]);
        for p in (0..starts.len()).filter(|&p| computer(p) && !own[p] && starts[p].is_some()) {
            if !(0..starts.len()).any(|q| q != p && land(q) == land(p)) {
                let places = doc.info().players[p].start.into_iter().collect();
                self.add(Severity::Warning, Fault::ComputerAlone(p as u8), 1, places, None);
            }
        }
    }

    fn contents(&mut self) {
        use Severity::Warning;
        let doc = self.doc;
        let info = doc.info();
        let mut add = |fault| self.add(Warning, fault, 1, Vec::new(), None);
        if info.mode == Mode::Mission {
            // the missions of the other games have their rules in the program
            let rules = doc.original().parts.iter().any(|p| p.kind == 10 && p.data.is_some());
            if doc.ground() == Game::S4 && info.script.is_none() && !rules {
                add(Fault::NoRules);
            }
        } else {
            let kinds_of = tidy::object_kinds(doc);
            let mut objects = vec![false; kinds_of.len()];
            for &o in doc.layer(Layer::Object) {
                objects[o as usize] = true;
            }
            let any = |k: ObjectKind| objects.iter().zip(&kinds_of).skip(1).any(|(&there, &kind)| there && kind == k);
            if !any(ObjectKind::Tree) {
                add(Fault::NoTrees);
            }
            if !any(ObjectKind::Stone) {
                add(Fault::NoStones);
            }
            let mut found = [false; Resource::ALL.len()];
            for &v in doc.layer(Layer::Resource) {
                if let Some((r, 1..)) = Resource::read(v) {
                    found[Resource::ALL.iter().position(|&x| x == r).unwrap_or(0)] = true;
                }
            }
            for r in [Resource::Coal, Resource::Iron, Resource::Gold, Resource::Fish] {
                if Resource::ALL.iter().zip(found).any(|(&x, there)| x == r && !there) {
                    add(Fault::Missing(r));
                }
            }
            if doc.ground().has_rings() {
                let ground = kinds(doc);
                let river = |&t: &u16| ground.get(t as usize).copied().flatten() == Some(Kind::River);
                if !doc.full_layer(Layer::Ground).iter().any(river) {
                    add(Fault::NoRiver);
                }
            }
        }
        if info.texts.is_empty() && !matches!(doc.ground(), Game::S1 | Game::S2) {
            add(Fault::NoText);
        }
    }
}

fn unfit_objects(doc: &Document) -> Vec<usize> {
    let ground = kinds(doc);
    let objects = tidy::object_kinds(doc);
    let bad = |&i: &usize| {
        let object = doc.get(Layer::Object, i);
        // things without a kind stand anywhere in shipped maps
        let kind = objects.get(object as usize).copied().unwrap_or(ObjectKind::Other);
        object != 0 && kind != ObjectKind::Other && !tidy::object_fits(doc, &ground, &objects, i)
    };
    (0..doc.cells()).filter(bad).collect()
}

fn unfit_resources(doc: &Document) -> Vec<usize> {
    let grid = doc.grid();
    let ground = kinds(doc);
    if let Some(rules) = Rules::of(doc, &grid) {
        let unfit = |&i: &usize| doc.resource(i).is_some_and(|(kind, _)| !rules.resource_fits(i, kind));
        return (0..doc.cells()).filter(unfit).collect();
    }
    let bad = |&i: &usize| doc.resource(i).is_some_and(|(r, _)| !tidy::resource_fits(doc, &ground, i, r));
    (0..doc.cells()).filter(bad).collect()
}

/// Numbers of the things of missing players, and of those in the water.
fn bad_things(doc: &Document) -> (Vec<usize>, Vec<usize>) {
    let players = doc.info().players.len();
    let list = || doc.things().iter().enumerate();
    let of_player = |k| matches!(k, ThingKind::Building | ThingKind::Settler | ThingKind::Vehicle);
    let nobody = list().filter(|(_, t)| of_player(t.kind) && t.owner as usize > players);
    let grid = doc.grid();
    // Settlers III counts ships as settlers
    let ship = |t: &crate::doc::Thing| {
        let name = doc.names().get(t.name);
        name.ends_with("ferry") || name.ends_with("ship")
    };
    let water = list().filter(|(_, t)| {
        matches!(t.kind, ThingKind::Settler | ThingKind::Goods)
            && !ship(t)
            && grid.index(t.x, t.y).is_none_or(|i| doc.is_water(i))
    });
    (nobody.map(|t| t.0).collect(), water.map(|t| t.0).collect())
}

impl Editor {
    /// Repairs one kind of problem over the whole map, as one step.
    pub fn repair(&mut self, fix: Fix) {
        self.repair_with(fix, None);
    }

    /// The same with the rules of a match, which some repairs need.
    pub fn repair_with(&mut self, fix: Fix, houses: Option<&dyn Houses>) {
        self.step("repair", |e| match fix {
            Fix::Land => houses.into_iter().for_each(|h| e.settle_all(h)),
            Fix::Soldiers => houses.into_iter().for_each(|h| e.man_all(h)),
            Fix::Ground => e.repair_ground(),
            Fix::Heights => e.level_everything(),
            Fix::Objects => {
                let mark = e.mark();
                for i in unfit_objects(e.doc()) {
                    e.set(Layer::Object, i, 0);
                }
                e.tidy(mark);
            }
            Fix::Resources => {
                for i in unfit_resources(e.doc()) {
                    e.set(Layer::Resource, i, 0);
                }
            }
            Fix::Ports => {
                let useless: Vec<usize> = {
                    let (doc, grid) = (e.doc(), e.grid());
                    let Some(Rules::Widelands(rules)) = Rules::of(doc, grid) else { return };
                    (0..grid.len()).filter(|&i| doc.get(Layer::Harbour, i) != 0 && !rules.is_port(i)).collect()
                };
                useless.into_iter().for_each(|i| e.set(Layer::Harbour, i, 0));
            }
            Fix::Things => {
                let (nobody, water) = bad_things(e.doc());
                let mut all = [nobody, water].concat();
                all.sort_unstable();
                all.dedup();
                all.into_iter().rev().for_each(|n| e.remove_thing(n));
            }
            Fix::Start(player) => e.move_start(player as usize),
            Fix::FirstHuman => e.edit_info("repair", |info| {
                let first = info.setups.iter_mut().filter_map(|s| s.places.first_mut());
                first.filter(|p| p.1 == slot::COMPUTER).for_each(|p| p.1 = slot::HUMAN);
            }),
        });
    }

    fn repair_ground(&mut self) {
        let grid = *self.grid();
        let Some(table) = Table::of(self.doc().ground()) else { return };
        let ground = self.doc().full_layer(Layer::Ground).into_owned();
        let new = if self.images().parts() > 1 {
            rings::repair_evenly(&grid, table, &ground)
        } else {
            rings::repair(&grid, table, &ground)
        };
        let mark = self.mark();
        for (i, t) in new {
            self.set(Layer::Ground, i, t);
        }
        self.tidy(mark);
    }

    /// Lowers what is too steep, and all water to height 0.
    fn level_everything(&mut self) {
        let mut flat = self.doc().clone();
        crate::whole::level_out(&mut flat);
        let mark = self.mark();
        for i in 0..flat.cells() {
            self.set(Layer::Height, i, flat.get(Layer::Height, i));
        }
        self.tidy(mark);
    }

    /// To the nearest place where a start is possible and has room.
    fn move_start(&mut self, player: usize) {
        let doc = self.doc();
        let grid = *self.grid();
        let Some(at) = doc.info().players.get(player).and_then(|p| p.start) else { return };
        let Some(at) = grid.index(at.0, at.1) else { return };
        let others = self.starts();
        let least = start_distance(doc.ground());
        let good = |i: usize| {
            start_fits(doc, i) == Some(true)
                && (!doc.ground().has_rings() || room(doc, i) >= START_ROOM)
                && others.iter().all(|&o| o == at || grid.distance(o, i) >= least)
        };
        let farthest = (grid.w.max(grid.h) as i32).min(200);
        let mut near: Vec<usize> = grid.around(at, farthest);
        near.sort_by_key(|&i| (grid.distance(at, i), i));
        if let Some(new) = near.into_iter().find(|&i| good(i)) {
            // checked positions cannot fail
            let _ = self.place_start(player, new);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::Brush;
    use crate::doc::{Player, Setup, Thing};
    use crate::terrain::{DEEP, GRASS};
    use crate::tools::Tool;

    fn faults(doc: &Document, severity: Severity) -> Vec<Fault> {
        check(doc).into_iter().filter(|p| p.severity == severity).map(|p| p.fault).collect()
    }

    /// An island with two players.
    fn island(game: Game) -> Editor {
        let mut e = Editor::new(Document::new(game, 0, 128, 128).unwrap());
        let grid = *e.grid();
        let at = |x, y| grid.index(x, y).unwrap();
        let grass = Tool::Ground { mix: vec![(GRASS, 1)], grow: rings::Grow::Auto };
        e.stroke(&grass, &Brush::round(20), at(35, 64), at(93, 64), 1).unwrap();
        e.place_start(0, at(35, 64)).unwrap();
        e.place_start(1, at(93, 64)).unwrap();
        e
    }

    #[test]
    fn a_good_map_has_no_errors() {
        for game in [Game::S3, Game::S4] {
            let e = island(game);
            assert_eq!(faults(e.doc(), Severity::Error), []);
            let missing = faults(e.doc(), Severity::Warning);
            assert!(missing.contains(&Fault::NoTrees) && missing.contains(&Fault::Missing(Resource::Coal)));
            assert!(!missing.contains(&Fault::Neighbours) && !missing.contains(&Fault::Steep), "{missing:?}");
        }
        let mut e = Editor::new(Document::new(Game::S2, 0, 64, 64).unwrap());
        let at = e.grid().index(20, 20).unwrap();
        e.place_start(0, at).unwrap();
        e.place_start(1, e.grid().index(50, 50).unwrap()).unwrap();
        assert_eq!(faults(e.doc(), Severity::Error), []);
        // no castle fits on a slope
        let above = e.grid().neighbours(at).nth(crate::grid::SOUTH_EAST).unwrap();
        e.set(Layer::Height, above, 14);
        assert_eq!(faults(e.doc(), Severity::Error), [Fault::StartGround(0)]);
        e.repair(Fix::Start(0));
        assert_eq!(faults(e.doc(), Severity::Error), []);
    }

    #[test]
    fn empty_maps() {
        for game in Game::ALL {
            let doc = Document::new(game, 0, 64, 64).unwrap();
            assert_eq!(faults(&doc, Severity::Error).contains(&Fault::NoStart(0)), game != Game::S1);
            assert_eq!(is_playable(&check(&doc)), game == Game::S1);
            // nothing but zeros
            let mut e = Editor::new(Document::blank(game, 0, 32, 32));
            assert!(faults(e.doc(), Severity::Error).contains(&Fault::NoPlayers));
            for p in check(e.doc()) {
                p.fix.into_iter().for_each(|f| e.repair(f));
            }
            assert_eq!(crate::fair::fairness(e.doc()), None);
        }
    }

    #[test]
    fn repairs() {
        for game in [Game::S3, Game::S4] {
            let mut e = island(game);
            let grid = *e.grid();
            let at = |x, y| grid.index(x, y).unwrap();
            // all kinds of damage, past the tools
            e.begin("damage");
            for y in 60..64 {
                e.set(Layer::Ground, at(0, y), GRASS);
                e.set(Layer::Ground, at(60, y), DEEP);
                e.set(Layer::Height, at(70, y), 90);
            }
            e.set(Layer::Ground, at(50, 50), 200);
            e.set(Layer::Height, at(3, 3), 5);
            e.set(Layer::Resource, at(64, 64), Resource::Gold.value(5));
            let tree = e.name(if game == Game::S4 { "s4:tree01a" } else { "s3:tree_1" }).unwrap();
            e.set(Layer::Object, at(4, 4), tree);
            let settler = e.name("s4:carrier").unwrap();
            let thing = Thing {
                kind: ThingKind::Settler, name: settler, x: 64, y: 64, owner: 5, amount: 1, garrison: Vec::new(), marks: 0,
            };
            e.add_thing(thing.clone()).unwrap();
            e.add_thing(Thing { owner: 0, x: 2, y: 2, ..thing }).unwrap();
            e.edit_info("setup", |i| {
                i.setups.push(Setup { name: String::new(), places: vec![(0, slot::COMPUTER), (1, slot::OPEN)] });
                i.players[1].start = Some((110, 10));
                i.players.resize(3, Player::default());
                i.players.truncate(2);
            });
            e.commit();
            let before = crate::file::write(e.doc());
            let found = check(e.doc());
            let mut fixes: Vec<Fix> = found.iter().filter_map(|p| p.fix).collect();
            fixes.sort();
            fixes.dedup();
            assert_eq!(fixes.len(), 7, "{found:?}");
            for (n, &fix) in fixes.iter().enumerate() {
                e.repair(fix);
                assert!(!check(e.doc()).iter().any(|p| p.fix == Some(fix)), "{fix:?} {:?}", check(e.doc()));
                assert_eq!(e.undo_label(), Some("repair"), "{n}");
            }
            assert_eq!(faults(e.doc(), Severity::Error), []);
            fixes.iter().for_each(|_| assert!(e.undo()));
            assert!(crate::file::write(e.doc()) == before);
        }
    }

    #[test]
    fn players() {
        let mut e = island(Game::S4);
        e.edit_info("players", |i| {
            i.players[0].tribe = "s4:dark".into();
            i.players[1].tribe = "s4:dark".into();
            i.players[1].start = Some((45, 64));
            i.players.push(Player::default());
        });
        let errors = faults(e.doc(), Severity::Error);
        assert_eq!(errors, [Fault::NoStart(2), Fault::StartsClose(0, 1), Fault::DarkTribes]);
        // the same is allowed in a mission
        e.edit_info("mission", |i| i.mode = Mode::Mission);
        assert_eq!(faults(e.doc(), Severity::Error), []);
        assert!(faults(e.doc(), Severity::Warning).contains(&Fault::NoRules));
    }
}
