// SPDX-License-Identifier: GPL-3.0-or-later

//! A match of The Settlers IV, told to the [`Stage`]. Whoever plays it says in the numbers of its files what is
//! there ([`Told`]): of the land and all that stands on it only what is new since the last time, of everything
//! else what is near the camera.

pub mod objects;
mod piles;
mod roofs;
pub mod words;

use std::collections::BTreeSet;

use anyhow::Result;
use wusel_gpu::gpu::Gpu;
use wusel_gpu3d::crowd::Crowd;
use wusel_gpu3d::{Cloud, Place, Renderer, Terrain};
use wusel_land::{Cover, Land, Shape, Yard};

use crate::Ground;
use crate::cast::everybody;
use crate::gait::{Actor, Table, digest, towards};
use crate::houses::{Fit, Old, yard};
use crate::maps::{self, Country, Game, Scale, Sort, What};
use crate::set::Found;
use crate::sizes;
use crate::stage::{Building, SINKS, Stage, State, falls};
use crate::stock::{Put, Stock, Wanted};
use crate::terms::{Beast, Doing, Folk, House as Home, Machine, Puff, Ware, Who, casting};
use crate::third;
use crate::view::{Played, Realm, Sources, load};
use crate::wild::{self, Painted, Soil};
use objects::{OWN, Shown};

type Node = (i32, i32);

/// How far piles of goods are turned.
const PILED: f32 = -0.6;

/// The land as it is now. Nodes are counted row by row.
pub trait Fields {
    fn height(&self, node: usize) -> u8;

    /// The number of its ground, and whether the Dark Tribe has it
    fn ground(&self, node: usize) -> (u8, bool);

    /// What stands there by the numbers of the files, and how far it has grown; 0 is nothing
    fn object(&self, node: usize) -> (u16, u8);

    /// From 0 (somebody of the player sees it) to 7 (nobody has ever seen it)
    fn fog(&self, node: usize) -> u8;

    /// Whose border stone is there: the player's number, or 0
    fn border(&self, node: usize) -> u8;
}

/// Which nodes are different now. One may be told more than once, or although nothing has happened there.
#[derive(Clone, Debug, Default)]
pub struct Changed {
    pub heights: Vec<u32>,
    pub grounds: Vec<u32>,
    pub objects: Vec<u32>,
    pub borders: Vec<u32>,
    pub fog: Vec<u32>,
}

/// How far a house is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Built {
    /// Its ground is not level yet
    Levelling,
    /// How much of the scaffold and of the house is there, from 0 to 1
    Rising([f32; 2]),
    Done,
    /// Only shown at the place where the player may build it
    Planned,
}

#[derive(Clone, Copy, Debug)]
pub struct House {
    pub id: u32,
    pub node: (u16, u16),
    pub tribe: u8,
    pub kind: u16,
    /// The player's number
    pub owner: u8,
    /// The picture of the flat view: its left upper corner from the node, and its size
    pub picture: ([i16; 2], [i16; 2]),
    pub built: Built,
    /// Seconds since its people began to work, and how long that takes
    pub work: Option<(f32, f32)>,
    pub stopped: bool,
    /// For those in which soldiers live
    pub soldiers: Option<u8>,
    /// How many smokes rise from it because of its damage
    pub hurt: u8,
    /// How much of its sphere of mana is there, from 0 to 1 (mushroom farms), and whether spores flow into it now
    pub sphere: Option<(f32, bool)>,
    /// Somebody of the player sees it now
    pub seen: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Person {
    pub id: u64,
    /// The type as in the files
    pub kind: u16,
    pub tribe: u8,
    pub owner: u8,
    /// Column and row, also between them
    pub at: [f32; 2],
    /// So many pixels away from there on the flat picture
    pub aside: [f32; 2],
    pub dir: u8,
    /// The number of the movement in the files; 0 if none
    pub movement: u16,
    pub walks: bool,
    /// Whether the movement is made, or somebody only waits with what belongs to it
    pub works: bool,
    /// Seconds since the movement began
    pub since: f32,
    /// The good carried
    pub good: u8,
    /// The house in which this one works
    pub home: Option<u32>,
    /// Falls since then, and is gone
    pub falls: bool,
    /// Seconds since a net has fallen over them
    pub caught: Option<f32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Pile {
    pub node: (u16, u16),
    pub aside: [f32; 2],
    pub good: u8,
    pub amount: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Craft {
    Warship,
    Ferry,
    Transport,
    Machine,
    Cart,
    Manakopter,
}

#[derive(Clone, Copy, Debug)]
pub struct Vehicle {
    pub id: u64,
    pub kind: Craft,
    pub tribe: u8,
    pub owner: u8,
    pub at: [f32; 2],
    /// Which way it looks, in directions: 1.5 is between south-east and south-west
    pub dir: f32,
    pub walks: bool,
    pub loaded: bool,
    /// How much of it is there, from 0 to 1
    pub done: f32,
    /// Seconds since it shot
    pub fired: Option<f32>,
    /// Up in the air
    pub flies: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Animal {
    pub id: u64,
    pub kind: u16,
    pub at: [f32; 2],
    pub dir: u8,
    pub walks: bool,
    pub dead: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missile {
    Arrow,
    Stone,
    Net,
    /// Dark magic, slime and spores
    Bolt,
    Slime,
    Spores,
}

/// Something that is thrown or shot.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub id: u64,
    pub kind: Missile,
    pub from: [f32; 2],
    pub to: [f32; 2],
    /// How much of its way it has flown
    pub part: f32,
    /// Seconds its whole way takes
    pub long: f32,
    pub size: f32,
}

/// Something that happens once, in the air or on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Effect {
    pub id: u64,
    /// The effect as in the files, those of the add-ons from 100 on
    pub kind: u16,
    pub at: [f32; 2],
    /// Seconds since it began
    pub since: f32,
    /// The colour of its pictures, as bright as can be, and how large they are, in units of the world
    pub colour: [f32; 3],
    pub size: f32,
}

/// A small animal that is only there to be seen: in the air, once out of the water, or in the pen of a farm.
#[derive(Clone, Copy, Debug)]
pub struct Critter {
    pub id: u64,
    /// By its picture: those in the air are effects, those in the water animals ([`words::flier`], [`words::swimmer`])
    pub beast: Beast,
    /// Where it comes from and goes to
    pub way: [[f32; 2]; 2],
    pub part: f32,
    /// Seconds since it came
    pub since: f32,
    /// And after how many it is gone again, if it comes out of the water only once
    pub once: Option<f32>,
}

/// A way of planks from the shore out over the water.
#[derive(Clone, Copy, Debug)]
pub struct Pier {
    pub id: u64,
    /// Where it begins
    pub node: (u16, u16),
    pub dir: u8,
    pub owner: u8,
}

/// Who fell goes up to heaven.
#[derive(Clone, Copy, Debug)]
pub struct Angel {
    pub id: u64,
    pub at: [f32; 2],
    /// How much of its way it has done
    pub part: f32,
}

/// Everything that the match says for one picture.
pub struct Told<'a> {
    /// Seconds of the match
    pub time: f32,
    /// How many columns and rows, and how far a row is shifted for whoever goes over the edge, if one can
    pub size: (u16, u16, Option<i32>),
    pub fields: &'a dyn Fields,
    pub changed: Changed,
    /// Colour and tribe of each player, the first one at 0
    pub players: &'a [([u8; 3], u8)],
    /// All of them, however far they are
    pub houses: Vec<House>,
    pub people: Vec<Person>,
    /// Soldiers in a house ([`Person::home`]): those on its roof first, each house's one after another
    pub guards: Vec<Person>,
    pub piles: Vec<Pile>,
    pub vehicles: Vec<Vehicle>,
    pub animals: Vec<Animal>,
    pub shots: Vec<Shot>,
    pub effects: Vec<Effect>,
    pub critters: Vec<Critter>,
    pub angels: Vec<Angel>,
    pub piers: Vec<Pier>,
    /// What the camera looks at, and how far around it something has to be shown
    pub about: ([f32; 2], f32),
}

/// What the player may choose about it.
#[derive(Clone, Debug, Default)]
pub struct Choice {
    /// Who shows whom, before the usual order
    pub folks: Vec<(Folk, Folk)>,
    /// Two peoples of a match don't look alike, if there are enough
    pub apart: bool,
    /// The ground the land is painted with
    pub soil: Soil,
}

/// The model of a house.
#[derive(Clone, Copy, PartialEq)]
enum Looks {
    /// One of the houses in stock
    Home(usize),
    /// A monument
    Made(&'static str),
}

/// A house that stands somewhere, or did just now.
struct Stood {
    stamp: u32,
    node: Node,
    /// Who built it, and what it is in the files
    kind: (Folk, u16),
    looks: Looks,
    fit: Fit,
    /// How high it is on the flat picture, in units
    high: f32,
    yard: Option<Yard>,
    owner: [u8; 3],
    seen: bool,
    /// Was there anything but a sign before it was gone?
    walls: bool,
    /// When it was gone
    gone: Option<f32>,
}

impl Stood {
    fn turn(&self, stock: &Stock) -> f32 {
        match self.looks {
            Looks::Home(home) => stock.homes[home].home.turn,
            Looks::Made(_) => 0.0,
        }
    }

    /// Its lowest and its highest corner, in its own directions.
    fn ends(&self, stock: &Stock) -> [[f32; 3]; 2] {
        match self.looks {
            Looks::Home(home) => stock.homes[home].home.ends,
            Looks::Made(_) => {
                let half = self.fit.wide / self.fit.scale / 2.0;
                [[-half, 0.0, -half], [half, self.high / self.fit.scale, half]]
            }
        }
    }
}

/// What stands on a node.
#[derive(Clone, Default)]
struct Plot {
    object: (u16, u8),
    border: u8,
    put: Vec<Put>,
}

/// A tree that somebody has cut down.
#[derive(Clone, Copy)]
struct Felled {
    began: f32,
    /// How far it has rotted
    sunk: f32,
    what: What,
}

pub struct Fourth {
    /// This one, or the third: see [`crate::third`]
    game: Game,
    shape: Shape,
    cast: Vec<(Folk, Folk)>,
    stamp: u32,
    colors: Vec<[u8; 3]>,
    plots: Vec<Plot>,
    /// Those that have to be looked at again
    fresh: Vec<u32>,
    levels: Vec<f32>,
    ends: [f32; 2],
    fog: Vec<u8>,
    hidden: Vec<bool>,
    flat: f32,
    known: Option<Vec<u8>>,
    /// Changes of the land wait here until the next ones are made, and since when
    waiting: BTreeSet<u32>,
    turning: BTreeSet<u32>,
    learnt: bool,
    made: f32,
    houses: Table<u32, Stood>,
    /// Level ground that is given back, and that is made
    yards: [Vec<Yard>; 2],
    /// Who works in which house, and for how long by now
    busy: Table<u32, (Who, f32)>,
    /// Which houses are in each square of so many nodes
    near: Table<(i32, i32), Vec<u32>>,
    /// Trees that fall or lie, and since when
    felled: Table<u32, Felled>,
    /// On which nodes something burns all the time
    fires: Table<u32, &'static [[f32; 3]]>,
    /// Where soldiers stand on the houses in stock
    roofs: Table<usize, (Vec<[f32; 3]>, f32)>,
    /// See [`Played::lacks`]
    lacks: bool,
    soil: Soil,
}

/// Seconds between two changes of the land.
const PACE: f32 = 0.2;
/// Nodes along a side of the squares in which houses are looked for.
const SQUARE: i32 = 8;
/// Seconds after which nothing is left of a house.
const RUINS: f32 = 9.0;
/// How large people are against those of the second game, whose houses are the same.
const LARGE: f32 = 1.3;
/// The best soldiers and the largest animals: see [`crate::view::Played::clear`].
pub const LARGEST: [f32; 2] = [LARGE * 1.08, 2.0];
/// More than any house has places for soldiers.
const GUARDS: usize = 12;
/// How large border stones are against those of the second game.
const POST: f32 = 0.5;
/// Those of the third game, and the way out over the water at its ports and shipyards, which is as long as its ships are far out.
const BORDER_POST: &str = "border-post";
const PIER: &str = "pier";
const PIERS: f32 = 0.6;
/// From this step of the fog on nothing is to be seen but the ground, and hardly that.
const UNSEEN: u8 = 6;
/// How bright the ground is in each step of it.
const BRIGHT: [u8; 8] = [255, 215, 170, 128, 85, 45, 15, 0];
const AROUND: [Node; 7] = [(0, 0), (1, 0), (1, 1), (0, 1), (-1, 0), (-1, -1), (0, -1)];

/// What stands somewhere, as a number for [`Stage::stand`].
#[derive(Clone, Copy)]
enum At {
    House,
    Sign,
    Ruin,
    Pile,
    Fire,
    Pier,
}

fn spot(which: u64, at: At) -> u64 {
    which << 3 | at as u64
}

/// One of the six directions, or something in between.
fn way(shape: &Shape, dir: f32) -> f32 {
    let way = |dir: usize| {
        let [x, z] = shape.place([(1, 0), (1, 1), (0, 1), (-1, 0), (-1, -1), (0, -1)][dir % 6]);
        let far = x.hypot(z);
        [x / far, z / far]
    };
    let (low, part) = (dir.floor(), dir - dir.floor());
    let ([a, b], [c, d]) = (way(low as usize), way(low as usize + 1));
    towards([a + (c - a) * part, b + (d - b) * part])
}

fn node_of(shape: &Shape, index: usize) -> Node {
    (index as i32 % shape.columns, index as i32 / shape.columns)
}

fn scale(game: Game) -> Scale {
    if game == Game::Third { maps::THIRD } else { maps::FOURTH }
}

/// The names of all that may grow, lie or drive about in a match of these tribes. `on`: the objects of its map. Whatever else comes
/// later is in [`Played::lacks`].
pub fn names(tribes: impl Iterator<Item = u8>, on: impl Iterator<Item = u16>) -> impl Iterator<Item = &'static str> + Send {
    let own = ["stubble", "wheat", "vines", "granite", "heap", "grass", "fern", "whiteflowers", "flowers", "pebbles", "branch", "arrow", "net", "angel", "pointer", "manasphere"];
    let (of_third, tribes): (Vec<u8>, Vec<u8>) = tribes.partition(|tribe| *tribe >= third::TRIBES);
    let sown = (1..=290).filter(|number| of_third.is_empty() && objects::sown(*number)).chain(third::sown().filter(|_| !of_third.is_empty()));
    let on: BTreeSet<u16> = on.chain(sown).collect();
    let built = [BORDER_POST, PIER].into_iter().filter(|_| !of_third.is_empty()).collect::<Vec<_>>();
    let all: BTreeSet<_> = on.into_iter().flat_map(objects::files).chain(own).chain(built).chain(tribes.into_iter().flat_map(words::monuments).copied()).collect();
    all.into_iter()
}

/// The machine or cart of a people, and seconds a shot of it takes.
fn machine(kind: Craft, folk: Folk) -> Option<(Machine, f32)> {
    use Machine::*;
    Some(match (kind, folk) {
        (Craft::Machine, Folk::Viking) => (HammerMachine, 3.0),
        (Craft::Machine, Folk::Mayan) => (StoneMachine, 2.4),
        (Craft::Machine, Folk::Trojan | Folk::Egyptian) => (Ballista, 2.6),
        (Craft::Machine, Folk::Chinese) => (Cannon, 2.4),
        (Craft::Machine, Folk::Amazon) => (Gong, 3.0),
        (Craft::Machine, _) => (Catapult, 3.0),
        (Craft::Cart, Folk::Viking) => (VikingCart, 0.0),
        (Craft::Cart, Folk::Mayan) => (MayanCart, 0.0),
        (Craft::Cart, Folk::Trojan) => (TrojanCart, 0.0),
        (Craft::Cart, _) => (RomanCart, 0.0),
        (Craft::Manakopter, _) => (Manakopter, 0.0),
        _ => return None,
    })
}

/// All that some peoples drive and fly.
pub fn machines(folks: &[Folk]) -> BTreeSet<Machine> {
    let kinds = |folk| [Craft::Machine, Craft::Cart, Craft::Manakopter].into_iter().filter_map(move |kind| machine(kind, folk));
    folks.iter().flat_map(|folk| kinds(*folk)).map(|(machine, _)| machine).collect()
}

impl Played<Fourth> {
    pub fn fourth(gpu: &Gpu, renderer: Renderer, sources: &Sources, told: &Told, choice: &Choice) -> Result<Played<Fourth>> {
        Self::of_game(Game::Fourth, gpu, renderer, sources, told, choice)
    }

    /// The same for one of the third game, whose numbers are in [`crate::third`].
    pub fn third(gpu: &Gpu, renderer: Renderer, sources: &Sources, told: &Told, choice: &Choice) -> Result<Played<Fourth>> {
        Self::of_game(Game::Third, gpu, renderer, sources, told, choice)
    }

    fn of_game(game: Game, gpu: &Gpu, renderer: Renderer, sources: &Sources, told: &Told, choice: &Choice) -> Result<Played<Fourth>> {
        let (houses, beasts): (Vec<Home>, _) = match game {
            Game::Third => (third::houses().collect(), vec![Beast::Fish, Beast::Pig]),
            _ => (words::houses().collect(), words::beasts()),
        };
        let folks: Vec<Folk> = told.players.iter().map(|(_, tribe)| words::folk(*tribe)).collect::<BTreeSet<_>>().into_iter().collect();
        let there: Vec<_> = sources.sets.folks().into_iter().collect();
        let cast = casting(&folks, &there, &choice.folks, choice.apart);
        let machines = machines(&folks);
        let folks: BTreeSet<_> = cast.iter().map(|(_, by)| *by).collect();
        let houses = folks.iter().flat_map(|folk| houses.iter().map(|house| (*folk, *house))).collect();
        let wanted = Wanted { houses, folks, alive: true, wide: false };
        let mut all = everybody(&wanted.folks, &beasts);
        all.extend(machines.into_iter().map(Who::Machine));
        let nodes = usize::from(told.size.0) * usize::from(told.size.1);
        let names = names(told.players.iter().map(|p| p.1), (0..nodes).map(|i| told.fields.object(i).0));
        let painted = Painted { large: 1.0, country: Country::Green, soil: choice.soil };
        let mut loaded = load(gpu, &renderer, sources, (&wanted, names, painted), &all)?;
        // Here every spot of earth on a meadow is one of the map
        loaded.ground.bald = 0.0;
        let (realm, land) = Fourth::new(game, told, cast, choice.soil);
        let mut played = Played::of(gpu, renderer, loaded, realm, land);
        played.tell(told);
        played.settle(gpu);
        Ok(played)
    }

    /// Has to be called for every picture.
    pub fn tell(&mut self, told: &Told) {
        self.show.handed();
        self.realm.show(told, &mut self.show.terrain, &mut self.show.crowd, &mut self.stage);
    }

    /// Something has come to the map that nothing on it looked like before (the script of a map can bring anything). Its model is there
    /// if all of it is made again.
    pub fn lacks(&self) -> bool {
        self.realm.lacks
    }

    /// The ground it is painted with.
    pub fn soil(&self) -> Soil {
        self.realm.soil
    }
}

impl Realm for Fourth {
    fn shape(&self) -> &Shape {
        &self.shape
    }

    fn scale(&self) -> Scale {
        scale(self.game)
    }

    fn node(&self, x: u16, y: u16) -> Node {
        (x.into(), y.into())
    }

    fn nearest(&self, [x, z]: [f32; 2]) -> (u16, u16) {
        let [column, row] = self.shape.grid(x, z);
        let spot = self.shape.spot(column, row);
        let nearest = (0..3).max_by(|a, b| spot.near[*a].total_cmp(&spot.near[*b])).unwrap_or(0);
        let (x, y) = node_of(&self.shape, self.shape.index(spot.corners[nearest]));
        (x as u16, y as u16)
    }

    fn levels(&self) -> &[f32] {
        &self.levels
    }

    fn ends(&self) -> [f32; 2] {
        self.ends
    }

    fn boxes<'a>(&'a self, stock: &'a Stock) -> Box<dyn Iterator<Item = ((u16, u16), Place, [[f32; 3]; 2])> + 'a> {
        let there = self.houses.values().filter(|h| h.gone.is_none() && h.walls);
        Box::new(there.map(|h| ((h.node.0 as u16, h.node.1 as u16), self.place(stock, h), h.ends(stock))))
    }

    fn known(&mut self) -> Option<Vec<u8>> {
        self.known.take()
    }
}

impl Fourth {
    fn new(game: Game, told: &Told, cast: Vec<(Folk, Folk)>, soil: Soil) -> (Fourth, Land) {
        let (columns, rows, round) = told.size;
        let scale = scale(game);
        let shape = Shape { columns: columns.into(), rows: rows.into(), field: scale.field, round };
        let nodes = shape.nodes();
        let fields = told.fields;
        let mut heights: Vec<u8> = (0..nodes).map(|i| fields.height(i)).collect();
        let middle = heights.len() / 2;
        let flat = f32::from(*heights.select_nth_unstable(middle).1) * scale.rise();
        let mut fourth = Fourth {
            game,
            shape,
            cast,
            stamp: 0,
            colors: Vec::new(),
            plots: vec![Plot::default(); nodes],
            fresh: (0..nodes as u32).collect(),
            levels: Vec::new(),
            ends: [0.0; 2],
            fog: (0..nodes).map(|i| fields.fog(i)).collect(),
            hidden: vec![false; nodes],
            flat,
            known: None,
            waiting: BTreeSet::new(),
            turning: BTreeSet::new(),
            learnt: true,
            made: f32::MIN,
            houses: Table::default(),
            yards: Default::default(),
            busy: Table::default(),
            near: Table::default(),
            felled: Table::default(),
            fires: Table::default(),
            roofs: Table::default(),
            lacks: false,
            soil,
        };
        fourth.hidden = (0..nodes).map(|i| fourth.amid(i)).collect();
        let heights = (0..nodes).map(|i| fourth.rise(fields, i)).collect();
        let cover = Cover::Nodes((0..nodes).map(|i| maps::fourth_ground(fields.ground(i).0)).collect());
        let tree = |i: &usize| matches!(objects::object(fields.object(*i).0, fields.object(*i).1), Shown::Stands(what) if what.sort == Sort::Tree);
        let woods: Vec<Node> = (0..nodes).filter(tree).map(|i| node_of(&shape, i)).collect();
        let mut land = Land::new(shape, heights, cover, &woods);
        for i in (0..nodes).filter(|i| fields.ground(*i).1) {
            land.wither(node_of(&shape, i), true);
        }
        land.touched();
        (fourth, land)
    }

    /// Whether a node lies amid what nobody has seen.
    fn amid(&self, index: usize) -> bool {
        let (c, r) = node_of(&self.shape, index);
        AROUND.iter().all(|(dc, dr)| self.fog[self.shape.index((c + dc, r + dr))] >= UNSEEN)
    }

    fn rise(&self, fields: &dyn Fields, node: usize) -> f32 {
        if self.hidden[node] { self.flat } else { f32::from(fields.height(node)) * self.scale().rise() }
    }

    fn by(&self, tribe: u8) -> Folk {
        let folk = words::folk(tribe);
        self.cast.iter().find(|(f, _)| *f == folk).or(self.cast.first()).map_or(folk, |(_, by)| *by)
    }

    fn color(&self, player: u8) -> [u8; 3] {
        self.colors.get(usize::from(player).wrapping_sub(1)).copied().unwrap_or([200; 3])
    }

    fn place(&self, stock: &Stock, stood: &Stood) -> Place {
        let [x, z] = self.shape.place(stood.node);
        let level = self.levels[self.shape.index(stood.node)];
        Place::new([x + stood.fit.off[0], level, z + stood.fit.off[1]], stood.turn(stock), stood.fit.scale)
    }

    fn show(&mut self, told: &Told, terrain: &mut Terrain, crowd: &mut Crowd, stage: &mut Stage) {
        self.stamp = self.stamp.wrapping_add(1);
        if self.colors.len() != told.players.len() || self.colors.iter().zip(told.players).any(|(was, is)| *was != is.0) {
            self.colors = told.players.iter().map(|p| p.0).collect();
            self.fresh.extend(0..self.plots.len() as u32);
        }
        self.see(told);
        self.settle(told, &stage.stock);
        self.follow(told, terrain);
        let land = terrain.land();
        stage.begin(told.time);
        self.busy.clear();
        self.renew(told, land, stage);
        let ground = Ground(land);
        for pile in &told.piles {
            self.pile(stage, ground, pile);
        }
        for pier in &told.piers {
            self.pier(stage, ground, pier);
        }
        for person in &told.people {
            self.person(stage, ground, person);
        }
        for house in &told.houses {
            self.house(told, stage, house);
        }
        self.guards(told, stage, ground);
        self.ruins(told, stage);
        for vehicle in &told.vehicles {
            self.vehicle(stage, ground, vehicle);
        }
        for animal in &told.animals {
            let Some(beast) = words::beast(animal.kind) else { continue };
            let doing = if animal.dead { Doing::Die } else if animal.walks { Doing::Walk } else { Doing::Stand };
            let actor = Actor::new(Who::Beast(beast), self.shape.at(animal.at[0], animal.at[1]), way(&self.shape, animal.dir.into()), [255; 3]);
            stage.person(&Actor { id: Some(1 << 40 | animal.id), ..actor.doing(doing, 0.0, None) }, ground);
        }
        for shot in &told.shots {
            self.shot(stage, ground, shot);
        }
        for effect in &told.effects {
            if effect.kind == words::POINTER {
                let [x, z] = self.shape.at(effect.at[0], effect.at[1]);
                let at = [x, ground.height(x, z) + 1.4 + 0.6 * (told.time * 5.0).sin(), z];
                if let Some(put) = wild::put(stage.stock.nature("pointer"), &maps::made("pointer", LARGE), 0, at, Country::Green) {
                    stage.leans(put, [0.0; 2]);
                }
                continue;
            }
            let [x, z] = self.shape.at(effect.at[0], effect.at[1]);
            let at = [x, ground.height(x, z), z];
            for (i, part) in words::effect(effect.kind).iter().enumerate() {
                let Some(puff) = stage.air.as_ref().and_then(|air| air.puff(part.puff)) else { continue };
                if effect.since <= part.late {
                    continue;
                }
                // (the clouds of magic are about four units wide)
                let wide = (effect.size / 4.0).clamp(0.4, 2.0);
                let (tint, times) = match part.look {
                    words::Look::Own => ([1.0; 3], 1.0),
                    words::Look::Picture => (effect.colour, wide),
                    words::Look::Of(colour) => (colour, wide),
                };
                let cloud = Cloud::new(puff, at, effect.since - part.late, effect.id as u32 ^ i as u32);
                stage.blows(digest((effect.id, 77, i)), Cloud { size: part.size * times, tint, ..cloud });
            }
        }
        for critter in &told.critters {
            self.critter(stage, ground, critter);
        }
        for angel in &told.angels {
            let [x, z] = self.shape.at(angel.at[0], angel.at[1]);
            // (up there it gets smaller and smaller)
            let size = 0.8 * ((1.0 - angel.part) * 1.6).min(1.0);
            let at = [x, ground.height(x, z) + 0.5 + 4.0 * angel.part, z];
            if let Some((kind, mut place)) = wild::put(stage.stock.nature("angel"), &maps::made("angel", size), 0, at, Country::Green) {
                place.turn = 0.0;
                stage.leans((kind, place), [0.0; 2]);
            }
        }
        self.fall(told, stage);
        for (node, at) in &self.fires {
            let [x, z] = self.shape.place(node_of(&self.shape, *node as usize));
            if self.far(told, [x, z]) < 0.0 {
                burns(stage, at, &Place::new([x, self.levels[*node as usize], z], 0.0, OWN), *node);
            }
        }
        stage.end(crowd);
    }

    /// Takes over what the player knows of the land.
    fn see(&mut self, told: &Told) {
        for node in &told.changed.fog {
            let i = *node as usize;
            let fog = told.fields.fog(i);
            let was = std::mem::replace(&mut self.fog[i], fog);
            self.learnt |= was != fog;
            if (was >= UNSEEN) != (fog >= UNSEEN) {
                self.fresh.push(*node);
                let (c, r) = node_of(&self.shape, i);
                for (dc, dr) in AROUND {
                    let i = self.shape.index((c + dc, r + dr));
                    let amid = self.amid(i);
                    if std::mem::replace(&mut self.hidden[i], amid) != amid {
                        self.waiting.insert(i as u32);
                    }
                }
            }
        }
        self.waiting.extend(&told.changed.heights);
        self.turning.extend(&told.changed.grounds);
        self.fresh.extend(told.changed.objects.iter().chain(&told.changed.borders));
    }

    /// Which houses are there by now, and which are gone.
    fn settle(&mut self, told: &Told, stock: &Stock) {
        let pixels = self.scale().pixels;
        let old = Old::new(pixels, self.shape.field);
        for house in &told.houses {
            let kind = (self.by(house.tribe), house.kind);
            let owner = self.color(house.owner);
            let node = self.node(house.node.0, house.node.1);
            if self.houses.get(&house.id).is_none_or(|h| h.kind != kind || h.node != node || h.gone.is_some()) {
                let (from, size) = house.picture;
                let zoom = pixels[0] / self.shape.field;
                let (looks, fit) = if let Some(made) = words::monument(house.tribe, house.kind) {
                    (Looks::Made(made), Fit { scale: OWN, off: [0.0; 2], wide: f32::from(size[0]) / zoom })
                } else {
                    let Some((home, house)) = words::house(house.kind).and_then(|house| Some((stock.home(kind.0, house)?, house))) else { continue };
                    (Looks::Home(home), Fit::new(self.game, &old, &sizes::Kind { name: "", size, from, house }, &stock.homes[home].home))
                };
                let high = f32::from(size[1]) / zoom;
                self.forget(house.id);
                let stood = Stood { stamp: 0, node, kind, looks, fit, high, yard: None, owner, seen: false, walls: false, gone: None };
                self.houses.insert(house.id, stood);
                for square in self.squares(node, fit.wide) {
                    self.near.entry(square).or_default().push(house.id);
                }
            }
            let Some(stood) = self.houses.get_mut(&house.id) else { continue };
            (stood.stamp, stood.owner, stood.seen) = (self.stamp, owner, house.seen);
            stood.walls = match house.built {
                Built::Levelling => false,
                Built::Rising([frame, walls]) => frame + walls > 0.0,
                Built::Done => true,
                // (it leaves nothing behind)
                Built::Planned => false,
            };
            if stood.yard.is_none() && !matches!(house.built, Built::Levelling | Built::Planned) {
                let yard = yard(Game::Fourth, &self.shape, node, &stood.fit);
                stood.yard = Some(yard);
                self.yards[1].push(yard);
            }
        }
        let mut over = Vec::new();
        for (id, stood) in self.houses.iter_mut().filter(|(_, h)| h.stamp != self.stamp) {
            let since = told.time - *stood.gone.get_or_insert(told.time);
            // (what nobody has seen falling in is just not there; and in a replay time also goes back)
            if !(stood.seen && stood.walls && (0.0..RUINS).contains(&since)) {
                over.push(*id);
            }
        }
        for id in over {
            self.forget(id);
        }
    }

    /// The squares of nodes that a house reaches into.
    fn squares(&self, (c, r): Node, wide: f32) -> BTreeSet<Node> {
        let far = (wide / self.shape.field) as i32 / 2 + 3;
        let at = |dc: i32, dr: i32| {
            let (c, r) = node_of(&self.shape, self.shape.index((c + dc, r + dr)));
            (c.div_euclid(SQUARE), r.div_euclid(SQUARE))
        };
        let steps = || (-far..=far).step_by(SQUARE as usize / 2).chain([far]);
        steps().flat_map(|dr| steps().map(move |dc| at(dc, dr))).collect()
    }

    fn forget(&mut self, id: u32) {
        let Some(stood) = self.houses.remove(&id) else { return };
        for square in self.squares(stood.node, stood.fit.wide) {
            if let Some(ids) = self.near.get_mut(&square) {
                ids.retain(|i| *i != id);
            }
        }
        if let Some(yard) = stood.yard {
            // (it may not even have been levelled yet)
            match self.yards[1].iter().position(|y| *y == yard) {
                Some(i) => drop(self.yards[1].swap_remove(i)),
                None => self.yards[0].push(yard),
            }
        }
    }

    /// Brings the land to where the match is, but not for every picture: each time the card gets new ground.
    fn follow(&mut self, told: &Told, terrain: &mut Terrain) {
        let first = self.levels.is_empty();
        if !first && (0.0..PACE).contains(&(told.time - self.made)) {
            return;
        }
        if std::mem::take(&mut self.learnt) {
            self.known = Some(self.fog.iter().map(|f| BRIGHT[usize::from(*f).min(7)]).collect());
        }
        let shape = self.shape;
        let mut moved: Vec<(Node, i32)> = Vec::new();
        let mut near = |node: u32, far| {
            let node = node_of(&shape, node as usize);
            moved.push((node, far));
            node
        };
        let raised: Vec<(Node, f32)> = std::mem::take(&mut self.waiting).into_iter().map(|i| (near(i, 2), self.rise(told.fields, i as usize))).collect();
        let turned: Vec<(Node, (u8, bool))> = std::mem::take(&mut self.turning).into_iter().map(|i| (near(i, 1), told.fields.ground(i as usize))).collect();
        let [old, new] = std::mem::take(&mut self.yards);
        for yard in old.iter().chain(&new) {
            let [c, r] = shape.grid(yard.at[0], yard.at[1]);
            moved.push(((c.round() as i32, r.round() as i32), (yard.wide * 1.5 / shape.field) as i32 + 3));
        }
        if !moved.is_empty() {
            terrain.change(move |land: &mut Land| {
                land.raze(&old);
                land.raise(&raised);
                for (node, (to, dark)) in &turned {
                    land.turn(*node, [maps::fourth_ground(*to); 2]);
                    land.wither(*node, *dark);
                }
                land.build(&new);
            });
            self.made = told.time;
        }
        let ground = Ground(terrain.land());
        let level = |i: usize| {
            let [x, z] = shape.place(node_of(&shape, i));
            ground.height(x, z)
        };
        if first {
            self.levels = (0..shape.nodes()).map(level).collect();
            self.ends = self.levels.iter().fold([f32::MAX, f32::MIN], |[low, high], l| [low.min(*l), high.max(*l)]);
            return;
        }
        let around = moved.iter().flat_map(|((c, r), far)| (-far..=*far).flat_map(move |dr| (-far..=*far).map(move |dc| (c + dc, r + dr))));
        let mut around: Vec<usize> = around.map(|node| shape.index(node)).collect();
        around.sort_unstable();
        around.dedup();
        for i in around {
            let level = level(i);
            self.ends = [self.ends[0].min(level), self.ends[1].max(level)];
            // (what grows by itself doesn't where the ground is worn)
            if std::mem::replace(&mut self.levels[i], level) != level || self.plots[i].object.0 == 0 {
                self.fresh.push(i as u32);
            }
        }
    }

    /// Looks again at what stands where something has changed.
    fn renew(&mut self, told: &Told, land: &Land, stage: &mut Stage) {
        let mut fresh = std::mem::take(&mut self.fresh);
        fresh.sort_unstable();
        fresh.dedup();
        let mut changes = [Vec::new(), Vec::new()];
        for index in fresh {
            let i = index as usize;
            let (object, border) = if self.fog[i] >= UNSEEN { ((0, 0), 0) } else { (told.fields.object(i), told.fields.border(i)) };
            let was = self.plots[i].object;
            match objects::object(object.0, object.1) {
                Shown::Stands(what) if object.0 != 0 && !objects::fires(object.0, what.file).is_empty() => drop(self.fires.insert(index, objects::fires(object.0, what.file))),
                _ => drop(self.fires.remove(&index)),
            }
            let put = self.grows(told, (land, &stage.stock), index, (was, object), border);
            let plot = &mut self.plots[i];
            (plot.object, plot.border) = (object, border);
            if plot.put != put {
                changes[0].append(&mut plot.put);
                changes[1].extend(&put);
                plot.put = put;
            }
        }
        let [old, new] = changes;
        if !(old.is_empty() && new.is_empty()) {
            stage.instead(old, new);
        }
    }

    fn grows(&mut self, told: &Told, (land, stock): (&Land, &Stock), index: u32, (was, object): ((u16, u8), (u16, u8)), border: u8) -> Vec<Put> {
        let node = node_of(&self.shape, index as usize);
        let ([x, z], level, ground) = (self.shape.place(node), self.levels[index as usize], Ground(land));
        let put = |what: &What, which, at| wild::put(stock.nature(what.file), what, which, at, Country::Green);
        let mut puts = Vec::new();
        let shown = if object.0 == 0 || self.fog[index as usize] >= UNSEEN { Shown::Nothing } else { objects::object(object.0, object.1) };
        if !matches!(shown, Shown::Falls(_) | Shown::Lies(_)) {
            self.felled.remove(&index);
        }
        if let Shown::Stands(what) | Shown::Falls(what) | Shown::Lies(what) = shown {
            if stock.missing(what.file) && !self.lacks {
                self.lacks = true;
                log::info!("{} has come to the map ({}), which was nowhere on it", what.file, objects::name(object.0));
            }
        }
        match shown {
            Shown::Stands(what) if what.file == maps::STUBBLE => {
                // (flat as it is, it has to follow the ground)
                puts.extend((0..).zip(maps::tufts()).filter_map(|(i, [dx, dz])| {
                    let [x, z] = [x + dx * what.size, z + dz * what.size];
                    put(&what, index.wrapping_mul(16).wrapping_add(i), [x, ground.height(x, z), z])
                }));
            }
            Shown::Stands(what) if what.file == objects::FOLIAGE => {
                puts.extend((0..).zip(objects::litter(object.0)).filter_map(|(i, [dx, dz])| {
                    let [x, z] = [x + dx, z + dz];
                    put(&what, index.wrapping_mul(32).wrapping_add(i), [x, ground.height(x, z), z])
                }));
            }
            Shown::Stands(What { sort: Sort::Flag(whose), .. }) => puts.extend(stock.flag([x, level, z], self.color(whose as u8 + 1))),
            Shown::Stands(what) => {
                let turned = objects::turned(object.0);
                let at = match objects::beside(object.0) {
                    [0.0, 0.0] => [x, level, z],
                    [dx, dz] => [x + dx, ground.height(x + dx, z + dz), z + dz],
                };
                puts.extend(put(&what, index, at).map(|(kind, mut place)| {
                    place.turn += turned;
                    (kind, place)
                }));
            }
            Shown::Falls(what) | Shown::Lies(what) => {
                let falls = matches!(shown, Shown::Falls(_));
                // (who comes later finds it on the ground)
                let began = if falls && was.0 == object.0 { told.time } else { told.time - 100.0 };
                let sunk = f32::from(object.1.saturating_sub(5)) * 0.12;
                self.felled.entry(index).and_modify(|f| f.sunk = sunk).or_insert(Felled { began, sunk, what });
            }
            Shown::Sign(found, much) => puts.extend(stock.sign(found, much).map(|kind| (kind, Place::new([x, level, z], 0.0, 0.8)))),
            Shown::Nothing | Shown::Unknown => {
                let what = if border == 0 { maps::sown(land, node, Country::Green) } else { None };
                puts.extend(what.and_then(|what| put(&what, index, [x, level, z])));
            }
        }
        if border > 0 {
            // (beside what stands there)
            let aside = if object.0 == 0 { 0.0 } else { 0.55 };
            let [x, z] = [x - aside, z + aside];
            let sea = land.water(x, z).is_some_and(|water| water > land.height(x, z) + 0.1);
            let (at, owner) = ([x, ground.height(x, z), z], self.color(border));
            let posts = stock.nature(BORDER_POST);
            puts.extend(match wild::put(posts, &maps::made(BORDER_POST, 1.0), 0, at, Country::Green) {
                Some((kind, place)) if self.game == Game::Third && !sea => Some((kind, place.owned(owner))),
                _ => stock.border(at, POST, sea, owner),
            });
        }
        puts
    }

    /// Trees that fall over, and lie there until the earth has them back.
    fn fall(&mut self, told: &Told, stage: &mut Stage) {
        for (index, tree) in &self.felled {
            let [x, z] = self.shape.place(node_of(&self.shape, *index as usize));
            let at = [x, self.levels[*index as usize] - tree.sunk, z];
            if self.far(told, [x, z]) > 0.0 {
                continue;
            }
            if let Some(put) = wild::put(stage.stock.nature(tree.what.file), &tree.what, *index, at, Country::Green) {
                let (angle, side) = (falls((told.time - tree.began).max(0.0), 1.5), wusel_land::chance(index.wrapping_mul(31) + 7) * std::f32::consts::TAU);
                stage.leans(put, [angle * side.cos(), angle * side.sin()]);
            }
        }
    }

    /// How far something is outside of what has to be shown.
    fn far(&self, told: &Told, at: [f32; 2]) -> f32 {
        let [dx, dz] = self.shape.way(told.about.0, at);
        dx.hypot(dz) - told.about.1
    }

    fn house(&self, told: &Told, stage: &mut Stage, house: &House) {
        let Some(stood) = self.houses.get(&house.id).filter(|h| h.gone.is_none() && h.seen) else { return };
        let place = self.place(&stage.stock, stood);
        if self.far(told, [place.at[0], place.at[2]]) > stood.fit.wide {
            return;
        }
        let home = match stood.looks {
            Looks::Home(home) => home,
            Looks::Made(file) if house.built != Built::Levelling => {
                self.monument(stage, house, stood, file, place);
                return self.smokes(stage, house, stood, &place);
            }
            Looks::Made(_) => 0,
        };
        let mut seen = Building::new(spot(house.id.into(), At::House), home, place, stood.owner);
        match house.built {
            Built::Levelling => {
                let at = self.place(&stage.stock, stood).at;
                let key = digest(at.map(f32::to_bits));
                return stage.stand(spot(house.id.into(), At::Sign), key, |stock, puts| puts.extend(stock.sign(Found::Nothing, 0).map(|kind| (kind, Place::new(at, 0.0, 0.8)))));
            }
            Built::Rising([frame, walls]) => seen.state = State::Rising { frame, walls },
            Built::Planned => {}
            Built::Done => {
                let busy = self.busy.get(&house.id);
                // (a movement is over sooner or later, but a house goes on)
                seen.work = house.work.or(busy.map(|(_, since)| (since.rem_euclid(WORKS), WORKS)));
                seen.worker = busy.map(|(who, _)| *who).or_else(|| stage.stock.homes[home].house.trade().map(|trade| Who::Person(self.by(house.tribe), trade)));
                seen.open = busy.is_some();
                seen.lively = if seen.work.is_some() { 1.0 } else { 0.0 };
                seen.soldiers = house.soldiers.map(|many| (many, None));
                seen.stopped = house.stopped;
            }
        }
        stage.house(&seen);
        self.smokes(stage, house, stood, &place);
        if let Some(sphere) = house.sphere {
            self.sphere(told, stage, house.id, stood, &place, sphere);
        }
    }

    /// The sphere of mana above a mushroom farm, as large as what has flown into it.
    fn sphere(&self, told: &Told, stage: &mut Stage, id: u32, stood: &Stood, place: &Place, (much, flows): (f32, bool)) {
        let top = stood.ends(&stage.stock)[1][1] * stood.fit.scale;
        // (twice as much is not twice as wide)
        let wide = SPHERE * much.cbrt();
        let at = [place.at[0], place.at[1] + top + SPHERE + 0.1 * (told.time * 1.3).sin(), place.at[2]];
        if much > 0.0 && let Some(put) = wild::put(stage.stock.nature("manasphere"), &maps::made("manasphere", wide), 0, at, Country::Green) {
            stage.leans(put, [0.0; 2]);
        }
        if flows && let Some(effect) = stage.air.as_ref().and_then(|air| air.puff(Puff::Spores)) {
            stage.blows(digest((id, 79)), Cloud { size: 0.8, ..Cloud::new(effect, at, told.time, id) });
        }
    }

    /// Whoever keeps watch on a tower. Where a model has room for fewer than there are, the others are inside.
    fn guards(&mut self, told: &Told, stage: &mut Stage, ground: Ground) {
        let mut before = (0, 0);
        for guard in &told.guards {
            let Some(id) = guard.home else { continue };
            before = if before.0 == id { (id, before.1 + 1) } else { (id, 0) };
            let Some(stood) = self.houses.get(&id).filter(|h| h.gone.is_none() && h.seen) else { continue };
            let (Looks::Home(home), place) = (stood.looks, self.place(&stage.stock, stood)) else { continue };
            if self.far(told, [place.at[0], place.at[2]]) > stood.fit.wide {
                continue;
            }
            let size = LARGE * (1.0 + 0.04 * f32::from(words::rank(guard.kind).saturating_sub(1)));
            let (spots, below) = self.roofs.entry(home).or_insert_with(|| {
                let house = &stage.stock.homes[home].home;
                let [x, _, z] = Place::new([0.0; 3], house.turn, 1.0).within([0.0, 0.0, 1.0]);
                let fires: Vec<_> = house.bursts.iter().map(|b| b.from).collect();
                house.model.meshes.get(1).map_or((Vec::new(), 1.0), |mesh| roofs::spots((mesh, &fires), house.ends, [x, z], LARGE / place.size, GUARDS))
            });
            let (Some(spot), size) = (spots.get(before.1), size * *below) else { continue };
            let [x, y, z] = place.on(*spot);
            let Some(trade) = words::trade(guard.kind) else { continue };
            let act = words::movement(guard.movement);
            let doing = act.doing.filter(|_| guard.works).unwrap_or(Doing::Stand);
            // (whoever has nothing to do looks away from the house)
            let turn = if guard.works { way(&self.shape, guard.dir.into()) } else { towards([x - place.at[0], z - place.at[2]]) };
            let actor = Actor::new(Who::Person(self.by(guard.tribe), trade), [x, z], turn, self.color(guard.owner));
            let actor = actor.doing(doing, guard.since, None).holds(words::weapon(guard.kind).or(act.holds));
            stage.person(&Actor { id: Some(guard.id), size, up: y - ground.height(x, z), ..actor }, ground);
        }
    }

    /// Nobody lives in it and nothing moves there, but some have a fire.
    fn monument(&self, stage: &mut Stage, house: &House, stood: &Stood, file: &'static str, place: Place) {
        let Some((kind, _)) = wild::put(stage.stock.nature(file), &maps::made(file, OWN), 0, place.at, Country::Green) else { return };
        match house.built {
            Built::Rising([frame, walls]) => {
                stage.rises((kind, place), place.at[1] + stood.high * 1.3 * (frame + walls) / 2.0);
            }
            _ => {
                stage.stand(spot(house.id.into(), At::House), digest((place.at.map(f32::to_bits), file)), |_, puts| puts.push((kind, place)));
                burns(stage, objects::burning(file), &place, house.id);
            }
        }
    }

    /// What rises from a house that has been hit: the worse, the more.
    fn smokes(&self, stage: &mut Stage, house: &House, stood: &Stood, place: &Place) {
        let [low, high] = stood.ends(&stage.stock);
        for i in 0..u32::from(house.hurt.min(6)) {
            // (at the walls all around it: inside of them nobody would see much of it)
            let turn = (i as f32 + 0.3 * wusel_land::chance(house.id.wrapping_mul(16).wrapping_add(i))) * 2.4 + house.id as f32;
            let [a, b] = [turn.cos(), turn.sin()].map(|x| 0.5 + 0.4 * x);
            let at = place.on([low[0] + (high[0] - low[0]) * a, high[1] * 0.5, low[2] + (high[2] - low[2]) * b]);
            // (smoke with a small fire below it, there at once as on the flat picture)
            for (n, (puff, size)) in [(Puff::Reek, 1.2), (Puff::Flames, 0.7)].into_iter().enumerate() {
                if let Some(effect) = stage.air.as_ref().and_then(|air| air.puff(puff)) {
                    stage.blows(digest((spot(house.id.into(), At::Fire), i, n)), Cloud { size, ..Cloud::new(effect, at, 3.0, house.id ^ i) });
                }
            }
        }
    }

    /// Houses that fall in, and what is left of them for a while.
    fn ruins(&self, told: &Told, stage: &mut Stage) {
        for (id, stood) in &self.houses {
            let Some(since) = stood.gone.map(|gone| (told.time - gone).max(0.0)) else { continue };
            let place = self.place(&stage.stock, stood);
            if self.far(told, [place.at[0], place.at[2]]) > stood.fit.wide {
                continue;
            }
            if since * SINKS < 1.0 {
                let state = State::Sinking(since);
                match stood.looks {
                    Looks::Home(home) => stage.house(&Building { state, ..Building::new(spot((*id).into(), At::House), home, place, stood.owner) }),
                    Looks::Made(file) => {
                        let by = (since * SINKS).powi(2) * stood.high;
                        let put = wild::put(stage.stock.nature(file), &maps::made(file, OWN), 0, [place.at[0], place.at[1] - by, place.at[2]], Country::Green);
                        put.into_iter().for_each(|put| stage.leans(put, [0.0; 2]));
                    }
                }
            }
            let size = match stood.fit.wide {
                ..5.0 => 0,
                5.0..8.0 => 1,
                _ => 2,
            };
            if since * SINKS > 0.7 {
                stage.stand(spot((*id).into(), At::Ruin), digest(place.at.map(f32::to_bits)), |stock, puts| puts.extend(stock.ruin(stood.kind.0, &place, size)));
            }
            if since < RUINS * 0.6 {
                for i in 0..3 + size as u32 * 2 {
                    let (out, turn) = (stood.fit.wide * 0.3 * ((i as f32 + 0.5) / 7.0).sqrt(), i as f32 * 2.4);
                    let at = [place.at[0] + out * turn.cos(), place.at[1], place.at[2] + out * turn.sin()];
                    if let Some(effect) = stage.air.as_ref().and_then(|air| air.puff(if i == 0 { Puff::Reek } else { Puff::Flames })) {
                        stage.blows(digest((spot((*id).into(), At::Ruin), i)), Cloud { size: 0.9, ..Cloud::new(effect, at, 0.0, id ^ i) });
                    }
                }
            }
        }
    }

    /// Pixels of the flat picture on the ground.
    fn aside(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [wide, high] = self.scale().pixels;
        [x * self.shape.field / wide, y / high * self.shape.place((0, 1))[1]]
    }

    /// The house in whose walls a place is, and the nearest place beside them. Houses here are larger than the
    /// room that the match keeps free for them.
    fn walls(&self, stock: &Stock, [x, z]: [f32; 2]) -> Option<(u32, [f32; 2])> {
        let [c, r] = self.shape.grid(x, z);
        let (c, r) = node_of(&self.shape, self.shape.index((c.round() as i32, r.round() as i32)));
        let ids = self.near.get(&(c.div_euclid(SQUARE), r.div_euclid(SQUARE)))?;
        ids.iter().find_map(|id| {
            let stood = self.houses.get(id).filter(|h| h.walls && h.gone.is_none())?;
            let place = self.place(stock, stood);
            let [low, high] = stood.ends(stock);
            let [dx, dz] = self.shape.way([place.at[0], place.at[2]], [x, z]);
            let [x, _, z] = place.within([dx, 0.0, dz]);
            // (roofs reach over the walls)
            let ends = [[low[0] * 0.85, high[0] * 0.85], [low[2] * 0.85, high[2] * 0.85]];
            if !(ends[0][0]..ends[0][1]).contains(&x) || !(ends[1][0]..ends[1][1]).contains(&z) {
                return None;
            }
            let ways = [(x - ends[0][0], [ends[0][0], z]), (ends[0][1] - x, [ends[0][1], z]), (z - ends[1][0], [x, ends[1][0]]), (ends[1][1] - z, [x, ends[1][1]])];
            let [x, z] = ways.into_iter().min_by(|a, b| a.0.total_cmp(&b.0))?.1;
            let [x, _, z] = place.on([x, 0.0, z]);
            Some((*id, [x, z]))
        })
    }

    fn person(&mut self, stage: &mut Stage, ground: Ground, person: &Person) {
        let folk = self.by(person.tribe);
        let who = words::trade(person.kind).map_or(Who::Donkey, |trade| Who::Person(folk, trade));
        let act = words::movement(person.movement);
        let ([x, z], [dx, dz]) = (self.shape.at(person.at[0], person.at[1]), self.aside(person.aside));
        let mut at = [x + dx, z + dz];
        let works = person.works && !person.walks;
        if let Some((house, beside)) = self.walls(&stage.stock, at) {
            if works && person.home == Some(house) {
                self.busy.insert(house, (who, person.since));
                return;
            }
            at = beside;
        }
        let doing = match act.doing {
            _ if person.falls => Doing::Die,
            _ if person.walks => Doing::Walk,
            Some(doing) if works => doing,
            _ => Doing::Stand,
        };
        let holds = words::weapon(person.kind).or(act.holds).or_else(|| words::ware(person.good));
        let actor = Actor::new(who, at, way(&self.shape, person.dir.into()), self.color(person.owner)).doing(doing, person.since, person.falls.then_some(FALLS)).holds(holds);
        // (the better a soldier, the taller)
        let size = LARGE * (1.0 + 0.04 * f32::from(words::rank(person.kind).saturating_sub(1)));
        stage.person(&Actor { id: Some(person.id), size, ..actor }, ground);
        if let Some(since) = person.caught {
            let at = [at[0], ground.height(at[0], at[1]) + 2.0 * (1.0 - 4.0 * since).max(0.0), at[1]];
            if let Some(net) = wild::put(stage.stock.nature("net"), &maps::made("net", size), 0, at, Country::Green) {
                stage.leans(net, [0.0; 2]);
            }
        }
    }

    /// Those in the air go to and fro, those in the water come out of it once.
    fn critter(&self, stage: &mut Stage, ground: Ground, critter: &Critter) {
        let [from, to] = critter.way.map(|at| self.shape.at(at[0], at[1]));
        let [dx, dz] = self.shape.way(from, to);
        let mut at = [from[0] + dx * critter.part, from[1] + dz * critter.part];
        if let Some((_, beside)) = self.walls(&stage.stock, at).filter(|_| critter.beast == Beast::Pig) {
            at = beside;
        }
        let dice = digest((critter.id, 3)) as u32 >> 8;
        // (in the flat view they are larger, too, than they would be)
        let (up, size) = match critter.beast {
            Beast::Butterfly => (1.0 + 0.25 * (critter.since * 3.0 + dice as f32).sin(), 1.6),
            Beast::Bird | Beast::Gull => (4.0 + (dice % 8) as f32 * 0.3, 2.0),
            _ => (0.0, LARGE),
        };
        // (what is done once begins where it begins; who only stands about does it by any clock)
        let doing = if critter.once.is_some() { Doing::Cheer } else { Doing::Stand };
        let actor = Actor::new(Who::Beast(critter.beast), at, towards([dx, dz]), [255; 3]).doing(doing, critter.since, critter.once);
        stage.person(&Actor { id: Some(1 << 43 | critter.id), size, up, ..actor }, ground);
    }

    fn pier(&self, stage: &mut Stage, ground: Ground, pier: &Pier) {
        let [x, z] = self.shape.place(self.node(pier.node.0, pier.node.1));
        let (at, turn, owner) = ([x, ground.height(x, z), z], way(&self.shape, pier.dir.into()), self.color(pier.owner));
        stage.stand(spot(pier.id, At::Pier), digest((at.map(f32::to_bits), pier.dir, owner)), |stock, puts| {
            let made = wild::put(stock.nature(PIER), &maps::made(PIER, PIERS), 0, at, Country::Green);
            puts.extend(made.map(|(kind, place)| (kind, Place::new(place.at, turn, place.size).owned(owner))));
        });
    }

    fn pile(&self, stage: &mut Stage, ground: Ground, pile: &Pile) {
        let Some(ware) = words::ware(pile.good) else { return };
        let ([x, z], [dx, dz]) = (self.shape.place(self.node(pile.node.0, pile.node.1)), self.aside(pile.aside));
        let mut at = [x + dx, z + dz];
        if let Some((_, beside)) = self.walls(&stage.stock, at) {
            at = beside;
        }
        let which = digest((pile.node, pile.aside.map(f32::to_bits), pile.good));
        let level = ground.height(at[0], at[1]);
        let key = digest((pile.amount, at.map(f32::to_bits), level.to_bits()));
        stage.stand(spot(which >> 3, At::Pile), key, |stock, puts| {
            let Some((kind, ends)) = stock.lying(ware) else { return };
            // (askew, as goods lie there)
            let around = Place::new([at[0], 0.0, at[1]], PILED, 1.0);
            puts.extend((0..usize::from(pile.amount)).map(|number| {
                let mut place = piles::place(ware, number, ends);
                place.at = around.on(place.at);
                place.at[1] += ground.height(place.at[0], place.at[2]).max(level - 0.3);
                place.turn += PILED;
                (kind, place)
            }));
        });
    }

    fn vehicle(&self, stage: &mut Stage, ground: Ground, vehicle: &Vehicle) {
        let folk = self.by(vehicle.tribe);
        let (at, turn, owner) = (self.shape.at(vehicle.at[0], vehicle.at[1]), way(&self.shape, vehicle.dir), self.color(vehicle.owner));
        let height = ground.height(at[0], at[1]);
        let ship = match vehicle.kind {
            Craft::Warship => 1.6,
            Craft::Transport => 1.4,
            Craft::Ferry => 1.35,
            Craft::Machine | Craft::Cart | Craft::Manakopter => return self.drives(stage, ground, vehicle, Actor::new(Who::Boat, at, turn, owner)),
        };
        let who = Who::Ship(folk);
        if vehicle.done < 1.0 {
            return stage.dock(who, Place::new([at[0], height, at[1]], turn, ship).owned(owner), vehicle.done);
        }
        let doing = if vehicle.walks { Doing::Walk } else { Doing::Stand };
        let actor = Actor::new(who, at, turn, owner).doing(doing, 0.0, None).holds(vehicle.loaded.then_some(Ware::Cargo));
        stage.person(&Actor { id: Some(1 << 41 | vehicle.id), size: ship, ..actor }, ground);
        if let Some((machine, shoots)) = machine(Craft::Machine, words::folk(vehicle.tribe)).filter(|_| vehicle.kind == Craft::Warship) {
            // What tells it from the others: its people's war machine stands on the deck, before the mast
            let (sin, cos) = turn.sin_cos();
            let doing = match vehicle.fired {
                Some(since) if since < shoots => (Doing::Shoot, since, Some(shoots)),
                _ => (Doing::Stand, 0.0, None),
            };
            let actor = Actor::new(Who::Machine(machine), [at[0] - sin * DECK[0], at[1] + cos * DECK[0]], turn, owner).doing(doing.0, doing.1, doing.2);
            stage.person(&Actor { id: Some(1 << 44 | vehicle.id), size: DECK[2], up: DECK[1], ..actor }, ground);
        }
    }

    /// What goes on wheels or flies; `actor` is where it is.
    fn drives(&self, stage: &mut Stage, ground: Ground, vehicle: &Vehicle, actor: Actor) {
        let Some((machine, shoots)) = machine(vehicle.kind, words::folk(vehicle.tribe)) else { return };
        let doing = |doing| actor.doing(doing, 0.0, None);
        let does = match vehicle.fired {
            Some(since) if since < shoots => actor.doing(Doing::Shoot, since, Some(shoots)),
            // (its screw turns fast)
            _ if vehicle.walks || vehicle.flies => doing(Doing::Walk),
            _ => doing(Doing::Stand),
        };
        let up = if vehicle.flies { FLIES } else { 0.0 };
        stage.person(&Actor { who: Who::Machine(machine), id: Some(1 << 41 | vehicle.id), up, ..does }, ground);
        if vehicle.kind == Craft::Cart {
            // The donkey is in the shafts
            let ([x, z], (sin, cos)) = (actor.at, actor.turn.sin_cos());
            let at = [x - sin * SHAFTS, z + cos * SHAFTS];
            let does = doing(if vehicle.walks { Doing::Walk } else { Doing::Stand });
            stage.person(&Actor { who: Who::Donkey, id: Some(1 << 42 | vehicle.id), at, ..does }, ground);
        }
    }

    fn shot(&self, stage: &mut Stage, ground: Ground, shot: &Shot) {
        let [from, to] = [shot.from, shot.to].map(|at| self.shape.at(at[0], at[1]));
        let [dx, dz] = self.shape.way(from, to);
        let (far, part) = (dx.hypot(dz), shot.part.clamp(0.0, 1.0));
        let ([low, high], [x, z]) = ([from, [from[0] + dx, from[1] + dz]].map(|[x, z]| ground.height(x, z) + 1.4), [from[0] + dx * part, from[1] + dz * part]);
        // Stones fly high, arrows nearly straight
        let bow = if shot.kind == Missile::Stone { 0.35 } else { 0.12 } * far;
        let at = [x, low + (high - low) * part + 4.0 * part * (1.0 - part) * bow, z];
        let key = digest((shot.id, 78));
        match shot.kind {
            Missile::Bolt | Missile::Slime | Missile::Spores => {
                let puff = match shot.kind {
                    Missile::Bolt => Puff::Bolt,
                    Missile::Slime => Puff::Slime,
                    _ => Puff::Spores,
                };
                if let Some(effect) = stage.air.as_ref().and_then(|air| air.puff(puff)) {
                    // What has come out of it stays behind
                    let speed = if (0.01..0.99).contains(&part) { 1.0 / shot.long.max(0.1) } else { 0.0 };
                    stage.blows(key, Cloud { size: shot.size, way: [dx * speed, (high - low) * speed, dz * speed], ..Cloud::new(effect, at, part * shot.long, key as u32) });
                }
            }
            Missile::Stone => {
                let stone = What { size: 0.3 * shot.size, left: Some(0.0), ..maps::rock("heap", 1.0) };
                if let Some(put) = wild::put(stage.stock.nature(stone.file), &stone, key as u32, at, Country::Green) {
                    stage.leans(put, [part * 9.0, part * 5.0]);
                }
            }
            Missile::Net => {
                if let Some(put) = wild::put(stage.stock.nature("net"), &maps::made("net", shot.size), 0, at, Country::Green) {
                    stage.leans(put, [part * 6.0, 0.0]);
                }
            }
            Missile::Arrow => {
                if let Some((kind, mut place)) = wild::put(stage.stock.nature("arrow"), &maps::made("arrow", shot.size), 0, at, Country::Green) {
                    let climbs = (high - low + 4.0 * (1.0 - 2.0 * part) * bow) / far.max(0.1);
                    place.turn = towards([dx, dz]);
                    stage.leans((kind, place), [0.0, -climbs.atan()]);
                }
            }
        }
    }
}

/// The fires on something, seen from its place. (They burn already when they are seen for the first time)
fn burns(stage: &mut Stage, fires: &[[f32; 3]], place: &Place, id: u32) {
    let Some(effect) = stage.air.as_ref().and_then(|air| air.puff(Puff::Flames)) else { return };
    for (i, at) in (0..).zip(fires) {
        stage.blows(digest((spot(id.into(), At::Fire), "own", i)), Cloud { size: 0.8, ..Cloud::new(effect, place.on(*at), 3.0, id ^ i) });
    }
}

/// Seconds in which a house does its work once, as long as somebody is at it.
const WORKS: f32 = 8.0;
/// Half the width of a mushroom farm's sphere of mana when it is full.
const SPHERE: f32 = 0.9;
/// Seconds in which somebody falls.
const FALLS: f32 = 0.9;
/// How high a manakopter flies.
const FLIES: f32 = 5.0;
/// Where the war machine of a warship stands: so far before its middle, so high above the water, and how large.
const DECK: [f32; 3] = [2.3, 2.0, 0.75];
/// Units from the middle of a cart to its donkey.
const SHAFTS: f32 = 1.6;
