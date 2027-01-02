// SPDX-License-Identifier: GPL-3.0-or-later

//! What the pictures of the second game (and of the first one, which is played by the same rules) are made
//! from, told to the [`Stage`]: a scene as `wusel-view-s2` draws it, with all of the map in it. The land
//! follows it, too.

use wusel_drawings::folk;
use wusel_formats_s1::content::object;
use wusel_formats_s2::content::{Building, Good, Job, Nation};
use wusel_formats_s2::map::Resource;
use wusel_formats_s2::terrain::Landscape;
use wusel_gpu3d::crowd::Crowd;
use wusel_gpu3d::{Cloud, Place, Terrain};
use wusel_land::{Cover, Land, Shape, Way as Path, Yard};
use wusel_view_s2::look::{
    AnimalPose, BorderDistance, BuildingInfo, Catapult, Clothes, Direction, Fight, FireInfo, NatureInfo, Person, PileInfo, Pose, Progress, SettlerInfo, ShipInfo, Species,
    RARE_TREES, Stage as Built, TreePhase, Work,
};
use wusel_view_s2::scene::{self, Fog, Foreign, Grid, RoadKind, Scene, Thing, Way, What as Told};

use std::ops::Range;

use crate::{Ground, drawn};
use crate::gait::{Actor, Table, digest, towards};
use crate::houses::{Fit, Old, across, yard};
use crate::maps::{self, Country, FIRST, Game, SECOND, Scale, Sort, What};
use crate::set::Found;
use crate::sizes::kinds;
use crate::stage::{Building as Seen, Stage, State, falls};
use crate::stock::{Dwelling, Put, Stock};
use crate::view::Realm;
use crate::terms::{Beast, Doing, Folk, House, Puff, Trade, Ware, Who, casting};
use crate::wild;

type Node = (i32, i32);

/// What the player may choose about it.
#[derive(Clone, Debug, Default)]
pub struct Choice {
    /// Who shows which people
    pub folks: Vec<(Folk, Folk)>,
    /// Two peoples of a match don't look alike, if there are enough
    pub apart: bool,
    /// Signs above houses that don't work, as in the 10th Anniversary
    pub signs: bool,
}

/// The people of the second game in words of all games.
pub fn folk(nation: Nation) -> Folk {
    match nation {
        Nation::Romans => Folk::Roman,
        Nation::Vikings => Folk::Viking,
        Nation::Africans => Folk::African,
        Nation::Japanese => Folk::Japanese,
    }
}

pub fn trade(job: Job) -> Trade {
    match job {
        Job::Helper => Trade::Helper,
        Job::Woodcutter => Trade::Woodcutter,
        Job::Fisher => Trade::Fisher,
        Job::Forester => Trade::Forester,
        Job::Carpenter => Trade::Carpenter,
        Job::Stonemason => Trade::Stonemason,
        Job::Hunter => Trade::Hunter,
        Job::Farmer => Trade::Farmer,
        Job::Miller => Trade::Miller,
        Job::Baker => Trade::Baker,
        Job::Butcher => Trade::Butcher,
        Job::Miner => Trade::Miner,
        Job::Brewer => Trade::Brewer,
        Job::PigBreeder => Trade::PigBreeder,
        Job::DonkeyBreeder => Trade::DonkeyBreeder,
        Job::IronFounder => Trade::IronFounder,
        Job::Minter => Trade::Minter,
        Job::Metalworker => Trade::Metalworker,
        Job::Armorer => Trade::Armorer,
        Job::Builder => Trade::Builder,
        Job::Planer => Trade::Digger,
        Job::Private => Trade::Private,
        Job::PrivateFirstClass => Trade::PrivateFirstClass,
        Job::Sergeant => Trade::Sergeant,
        Job::Officer => Trade::Officer,
        Job::General => Trade::General,
        Job::Geologist => Trade::Geologist,
        Job::Shipwright => Trade::Shipwright,
        Job::Scout => Trade::Scout,
        Job::CharBurner => Trade::CharBurner,
        Job::Winegrower => Trade::Winegrower,
        Job::Vintner => Trade::Vintner,
        Job::TempleServant => Trade::TempleServant,
        Job::Skinner => Trade::Skinner,
        Job::Tanner => Trade::Tanner,
        Job::LeatherWorker => Trade::LeatherWorker,
    }
}

pub fn ware(good: Good) -> Ware {
    match good {
        Good::Beer => Ware::Beer,
        Good::Tongs => Ware::Tongs,
        Good::Hammer => Ware::Hammer,
        Good::Axe => Ware::Axe,
        Good::Saw => Ware::Saw,
        Good::PickAxe => Ware::PickAxe,
        Good::Shovel => Ware::Shovel,
        Good::Crucible => Ware::Crucible,
        Good::RodAndLine => Ware::RodAndLine,
        Good::Scythe => Ware::Scythe,
        Good::WaterEmpty => Ware::EmptyBucket,
        Good::Water => Ware::Water,
        Good::Cleaver => Ware::Cleaver,
        Good::RollingPin => Ware::RollingPin,
        Good::Bow => Ware::Bow,
        Good::Boat => Ware::Boat,
        Good::Sword => Ware::Sword,
        Good::Iron => Ware::Iron,
        Good::Flour => Ware::Flour,
        Good::Fish => Ware::Fish,
        Good::Bread => Ware::Bread,
        Good::ShieldRomans | Good::ShieldVikings | Good::ShieldAfricans | Good::ShieldJapanese => Ware::Shield,
        Good::Wood => Ware::Wood,
        Good::Boards => Ware::Boards,
        Good::Stones => Ware::Stones,
        Good::Grain => Ware::Grain,
        Good::Coins => Ware::Coins,
        Good::Gold => Ware::Gold,
        Good::IronOre => Ware::IronOre,
        Good::Coal => Ware::Coal,
        Good::Meat => Ware::Meat,
        Good::Ham => Ware::Pig,
        Good::Grapes => Ware::Grapes,
        Good::Wine => Ware::Wine,
        Good::Skins => Ware::Skins,
        Good::Leather => Ware::Leather,
        Good::Armor => Ware::Armor,
    }
}

/// What a building looks like in its game.
pub fn stands(game: Game, building: Building, stage: Built) -> House {
    match (house(building), stage) {
        (House::Headquarters, Built::Tent) => House::Tent,
        (House::Headquarters, _) if game == Game::First => House::KnightsCastle,
        (house, _) => house,
    }
}

/// All that may come to stand in the land of a scene, and what already is there of the addons.
pub fn homes(scene: &Scene) -> std::collections::BTreeSet<House> {
    let game = Game::of(&scene.land);
    let there = scene.things.iter().filter_map(|thing| match thing.what {
        Told::Building(info) => Some(info.kind),
        _ => None,
    });
    let tent = (game == Game::Second).then_some(House::Tent);
    let told = scene.things.iter().filter_map(|thing| if let Told::Building(info) = thing.what { info.own } else { None });
    let drawn = scene.land.drawings.iter().copied().chain(told).filter_map(drawn::house);
    Building::ALL.into_iter().chain(there).map(|building| stands(game, building, Built::Finished)).chain(tent).chain(drawn).collect()
}

/// Is it the land of another game that is only shown as if it were Settlers II?
pub(crate) fn is_wide(grid: &Grid) -> bool {
    ![Grid::FIRST, Grid::SECOND].contains(grid)
}

/// What is to be seen of a building of a scene.
fn looks(game: Game, info: &BuildingInfo) -> House {
    info.own.and_then(drawn::house).unwrap_or_else(|| stands(game, info.kind, info.stage))
}

/// The good that lies in a place, whoever knows it.
fn lies(good: Option<Good>, other: Option<&Foreign>, place: usize) -> Option<Ware> {
    good.map(ware).or_else(|| other?.wares.get(place).copied().flatten().map(drawn::ware))
}

pub fn house(building: Building) -> House {
    match building {
        Building::Headquarters => House::Headquarters,
        Building::Barracks => House::Barracks,
        Building::Guardhouse => House::Guardhouse,
        Building::Watchtower => House::Watchtower,
        Building::Fortress => House::Fortress,
        Building::GraniteMine => House::GraniteMine,
        Building::CoalMine => House::CoalMine,
        Building::IronMine => House::IronMine,
        Building::GoldMine => House::GoldMine,
        Building::LookoutTower => House::LookoutTower,
        Building::Catapult => House::Catapult,
        Building::Woodcutter => House::Woodcutter,
        Building::Fishery => House::Fishery,
        Building::Quarry => House::Quarry,
        Building::Forester => House::Forester,
        Building::Slaughterhouse => House::Slaughterhouse,
        Building::Hunter => House::Hunter,
        Building::Brewery => House::Brewery,
        Building::Armory => House::Armory,
        Building::Metalworks => House::Metalworks,
        Building::IronSmelter => House::IronSmelter,
        Building::PigFarm => House::PigFarm,
        Building::Storehouse => House::Storehouse,
        Building::Mill => House::Mill,
        Building::Bakery => House::Bakery,
        Building::Sawmill => House::Sawmill,
        Building::Mint => House::Mint,
        Building::Well => House::Well,
        Building::Shipyard => House::Shipyard,
        Building::Farm => House::Farm,
        Building::DonkeyBreeding => House::DonkeyBreeding,
        Building::Harbor => House::Harbor,
        Building::Skinner => House::Skinner,
        Building::Vineyard => House::Vineyard,
        Building::Winery => House::Winery,
        Building::Temple => House::SmallTemple,
        Building::Tannery => House::Tannery,
        Building::LeatherWorks => House::LeatherWorks,
        Building::Charburner => House::Charburner,
    }
}

/// All that [`pack`] says.
pub const PACKS: [Beast; 4] = [Beast::Ox, Beast::Horse, Beast::Reindeer, Beast::Tapir];

/// Another pack animal than the donkey.
fn pack(beast: folk::Beast) -> Beast {
    match beast {
        folk::Beast::Ox => Beast::Ox,
        folk::Beast::Horse => Beast::Horse,
        folk::Beast::Reindeer => Beast::Reindeer,
        folk::Beast::Tapir => Beast::Tapir,
    }
}

/// All that [`beast`] says.
pub const BEASTS: [Beast; 7] = [Beast::Bear, Beast::Rabbit, Beast::Fox, Beast::Stag, Beast::Deer, Beast::Duck, Beast::Sheep];

fn beast(species: Species) -> Beast {
    match species {
        Species::PolarBear => Beast::Bear,
        Species::WhiteRabbit | Species::GreyRabbit => Beast::Rabbit,
        Species::Fox => Beast::Fox,
        Species::Stag => Beast::Stag,
        Species::Deer => Beast::Deer,
        Species::Duck => Beast::Duck,
        Species::Sheep => Beast::Sheep,
    }
}

fn found(resource: Resource) -> Found {
    match resource {
        Resource::Water => Found::Water,
        Resource::Coal => Found::Coal,
        Resource::Iron => Found::Iron,
        Resource::Gold => Found::Gold,
        Resource::Granite => Found::Stones,
        // (nobody looks for them)
        Resource::Fish => Found::Nothing,
    }
}

/// To the neighbours in the east, the south-east and the south-west.
const WAYS: [Node; 3] = [(1, 0), (1, 1), (0, 1)];

/// To the neighbour there.
fn step(direction: Direction) -> Node {
    match direction {
        Direction::East => (1, 0),
        Direction::SouthEast => (1, 1),
        Direction::SouthWest => (0, 1),
        Direction::West => (-1, 0),
        Direction::NorthWest => (-1, -1),
        Direction::NorthEast => (0, -1),
    }
}

const PLAYER: [u8; 3] = [150, 150, 150];

fn seconds(progress: Progress) -> (f32, Option<f32>) {
    (progress.done as f32 / 1e3, Some(progress.length.max(1) as f32 / 1e3))
}

/// The names of all that may grow and lie about in a match on such land, whatever the map.
pub fn names(land: &scene::Land) -> impl Iterator<Item = &'static str> + use<> {
    let (game, country) = (Game::of(land), land.landscape.into());
    let trees = (0..9).map(move |kind| game.tree(kind, country).file);
    let lies = maps::all_lying().map(|what| what.file);
    let lies = lies.chain((0..=255).filter(move |_| game == Game::First).filter_map(maps::first_object).map(|what| what.file));
    let wide = is_wide(&land.grid);
    let drawn = drawn::PLANTS.into_iter().chain(BRIDGES).filter(move |_| wide);
    trees.chain(lies).chain(drawn).chain(["heap", "wheat", "vines", "pile", "grass", "fern", "whiteflowers", "flowers", "pebbles", "branch"])
}

/// By whether it is for a busy road. They go along x, three units to each side.
const BRIDGES: [&str; 2] = ["bridge", "bridge-busy"];
const HALF_BRIDGE: f32 = 3.0;

/// How high one walks on a bridge above its ends, `part` of the way from one to the other.
fn arch(part: f32) -> f32 {
    let aside = (2.0 * part - 1.0) * HALF_BRIDGE / 3.05;
    1.05 * (1.0 - aside * aside)
}

/// So far around the charburner's pile the ground is level and trodden.
const PILE: f32 = 3.3;

/// Which of the [`maps::STAGES`] the charburner's pile is at.
fn burnt(pile: PileInfo) -> usize {
    match pile {
        PileInfo::Wood(percent) => usize::from(percent / 25).min(3),
        // (without any it is the wood alone)
        PileInfo::Cover(percent) => 3 + usize::from((percent.min(100) + 17) / 33),
        PileInfo::Smouldering => 7,
        PileInfo::Uncovering(0) => 6,
        PileInfo::Uncovering(step) => 7 + usize::from(step.min(5)),
        PileInfo::Harvest(step) => 13 + usize::from(step.min(5)),
    }
}

/// A house that stands somewhere.
#[derive(Clone, Copy)]
struct Stood {
    /// The last picture it was in
    stamp: u32,
    kind: (Folk, House),
    home: usize,
    fit: Fit,
    /// Its level ground, if that has been made
    yard: Option<Yard>,
    owner: [u8; 3],
    size: usize,
}

/// What grows on a node or lies there.
#[derive(Clone, Default)]
struct Plot {
    stamp: u32,
    told: Option<NatureInfo>,
    /// The height it was put on
    level: f32,
    put: Vec<Put>,
}

/// A stone at the border, or a buoy.
#[derive(Clone, Copy)]
struct Post {
    node: usize,
    /// Whether it stands on the node, not halfway to the next one
    there: bool,
    at: [f32; 3],
    /// Player number + 1
    owner: u8,
}

/// Which way to go from a node to be as far as one can from the roads there. `roads`: a bit each for east, south-east
/// and so on round.
fn off_the_roads(roads: u8) -> [f32; 2] {
    let from_roads = |gap: i32| (0..6).filter(|i| roads >> i & 1 != 0).map(|i| ((2 * i - gap + 18) % 12 - 6).abs()).min().unwrap_or(6);
    let gap = [3, 1, 5, 9, 7, 11].into_iter().rev().max_by_key(|gap| from_roads(*gap)).unwrap_or(3);
    let (south, east) = (gap as f32 * std::f32::consts::FRAC_PI_6).sin_cos();
    [east, south]
}

pub struct Second {
    game: Game,
    scale: Scale,
    pub shape: Shape,
    landscape: Landscape,
    /// Who shows each people of the match
    cast: Vec<(Folk, Folk)>,
    signs: bool,
    stamp: u32,
    /// The land as it was told the last time
    heights: Vec<u8>,
    lifts: Vec<f32>,
    terrains: Vec<[u8; 2]>,
    roads: Vec<[Option<RoadKind>; 3]>,
    stones: Vec<[u8; 4]>,
    /// Where one stands on each node, and the lowest and the highest of them
    levels: Vec<f32>,
    ends: [f32; 2],
    houses: Table<u32, Stood>,
    /// Of each node with any: to the east, the south-east and the south-west, and whether it is for a busy road
    bridges: Table<u32, [Option<bool>; 3]>,
    /// Where charburners have their piles, and when that was told
    piles: Table<u32, (u32, Yard)>,
    /// Bare earth where a field was, the same way
    soils: Table<u32, (u32, Path)>,
    plots: Vec<Plot>,
    /// Those to be looked at before their row is told of again
    grown: Vec<u32>,
    /// When each node was told to have a flag
    flags: Vec<u32>,
    /// Since when a tree lies there
    lying: Table<u32, (u32, f32)>,
    /// The border stones of each row
    posts: Vec<Vec<Post>>,
    /// A number for each row that is another one if they are others
    sums: Vec<u64>,
    /// On which nodes one stands
    marked: Vec<bool>,
    /// Whether something else is known now than when they were put there
    learnt: bool,
    /// What the player knew of each node of the scene the last time
    fog: Vec<Fog>,
    /// Which nodes of the scene lie amid what the player does not know. They are all as high as `flat`:
    /// hills would show themselves before the sky, however black they are
    hidden: Vec<bool>,
    flat: f32,
    /// What the player knows of the nodes here, if the renderer has not been told yet: see [`wusel_gpu3d::Renderer::known`]
    known: Option<Vec<u8>>,
    /// Whether the land has just been made
    new: bool,
}

/// What stands on a node, as a number for [`Stage::stand`].
#[derive(Clone, Copy)]
enum At {
    House = 0,
    Flag,
    Ruin,
    Heap,
    Border,
    Pile,
    Bridge,
}

/// So many nodes around its own a yard changes the ground.
fn reach(shape: &Shape, yard: &Yard) -> i32 {
    ((1.8 * yard.level / (0.8 * shape.field)).ceil() as i32 + 1).max(4)
}

/// The one in the middle, by size.
fn middle(mut all: Vec<f32>) -> f32 {
    let half = all.len() / 2;
    if all.is_empty() { 0.0 } else { *all.select_nth_unstable_by(half, f32::total_cmp).1 }
}

/// Are two long lists the same, as they are for most pictures? `code` says what of each is compared, many at once.
fn same<T, const N: usize>(a: &[T], b: &[T], code: impl Fn(&T) -> [u8; N]) -> bool {
    const MANY: usize = 64;
    let differ = |(a, b): (&[T], &[T])| {
        let each = a.iter().zip(b).map(|(a, b)| (code(a), code(b)));
        each.fold(0, |all, (a, b)| (0..N).fold(all, |all, i| all | (a[i] ^ b[i]))) != 0
    };
    a.len() == b.len() && !a.chunks(MANY).zip(b.chunks(MANY)).any(differ)
}

fn spot(node: usize, at: At) -> u64 {
    (node as u64) << 3 | at as u64
}

/// How much of the time that something burns there are flames; the rest of it there are only ashes.
const BURNS: f32 = 2.0 / 3.0;

/// The flames of a house of such a size, and what rises from them.
fn burns(stage: &mut Stage, here: &Here, at: [f32; 3], size: usize, info: FireInfo) {
    let gone = info.progress.fraction() / BURNS;
    if gone >= 1.0 || !here.seen {
        return;
    }
    let (many, far) = [(5, 1.4), (7, 2.1), (10, 3.0)][size.min(2)];
    // It grows, and in the end it dies down
    let high = (0.35 + gone * 6.5).min(1.0).min(0.3 + (1.0 - gone) * 2.8);
    let puffs = stage.air.as_ref().map(|air| (air.puff(Puff::Flames), air.puff(Puff::Reek)));
    let Some((Some(flames), Some(reek))) = puffs else { return };
    for i in 0..many {
        // Spread evenly, like the seeds of a sunflower
        let (out, turn) = (far * ((i as f32 + 0.5) / many as f32).sqrt(), i as f32 * 2.4 + here.index as f32);
        let from = [at[0] + out * turn.cos(), at[1], at[2] + out * turn.sin()];
        let dice = digest((here.index, i)) as u32;
        let size = high * (1.5 + 0.8 * (dice % 256) as f32 / 255.0);
        stage.blows(digest((spot(here.index, At::Ruin), i)), Cloud { size, ..Cloud::new(flames, from, 0.0, dice) });
    }
    let from = [at[0], at[1] + 1.0 + far * 0.5, at[2]];
    let size = high * (0.7 + 0.2 * size as f32);
    stage.blows(digest((spot(here.index, At::Ruin), many)), Cloud { size, ..Cloud::new(reek, from, 0.0, here.index as u32) });
}

impl Game {
    /// Whose land it is, of the two that are played by the same rules.
    fn of(land: &scene::Land) -> Game {
        if land.grid == Grid::FIRST { Game::First } else { Game::Second }
    }
}

impl Realm for Second {
    fn shape(&self) -> &Shape {
        &self.shape
    }

    fn scale(&self) -> Scale {
        Second::scale(self)
    }

    /// (the world of Settlers I has no edges and hardly any sea: there it looks endless and not repeated)
    fn again(&self) -> f32 {
        if self.game == Game::First { f32::INFINITY } else { self.shape().until_again() }
    }

    fn node(&self, x: u16, y: u16) -> Node {
        Second::node(self, x, y)
    }

    fn nearest(&self, [x, z]: [f32; 2]) -> (u16, u16) {
        let [column, row] = self.shape.grid(x, z);
        let spot = self.shape.spot(column, row);
        let nearest = usize::from(spot.near[1] > spot.near[0]);
        let nearest = if spot.near[2] > spot.near[nearest] { 2 } else { nearest };
        let node = self.shape.index(spot.corners[nearest]) as i32;
        // (that is on the map itself)
        let (x, y) = self.game.told(&self.shape, (node % self.shape.columns, node / self.shape.columns));
        (x as u16, y as u16)
    }

    fn levels(&self) -> &[f32] {
        &self.levels
    }

    fn ends(&self) -> [f32; 2] {
        self.ends
    }

    fn has_flag(&self, (x, y): (u16, u16)) -> bool {
        self.flags[self.shape.index(Second::node(self, x, y))] == self.stamp
    }

    fn boxes<'a>(&'a self, stock: &'a Stock) -> Box<dyn Iterator<Item = ((u16, u16), Place, [[f32; 3]; 2])> + 'a> {
        Box::new(self.houses.iter().map(|(index, stood)| {
            let index = *index as i32;
            let node = (index % self.shape.columns, index / self.shape.columns);
            let (x, y) = self.game.told(&self.shape, node);
            ((x as u16, y as u16), self.place(stock, node, stood), stock.homes[stood.home].home.ends)
        }))
    }

    fn known(&mut self) -> Option<Vec<u8>> {
        self.known.take()
    }
}

impl Second {
    /// Who has to be there to show this scene: each people of the match, and by whom.
    pub fn cast(scene: &Scene, there: &[Folk], choice: &Choice) -> Vec<(Folk, Folk)> {
        let mut folks: Vec<Folk> = scene.players.iter().map(|p| folk(p.nation)).collect();
        folks.sort();
        folks.dedup();
        casting(&folks, there, &choice.folks, choice.apart)
    }

    /// The land of a scene with its roads and houses, and what tells the stage about it from then on.
    pub fn new(scene: &Scene, stock: &Stock, cast: Vec<(Folk, Folk)>, choice: &Choice) -> (Second, Land) {
        let land = &scene.land;
        let (game, grid) = (Game::of(land), land.grid);
        let scale = match grid {
            Grid::FIRST => FIRST,
            Grid::SECOND => SECOND,
            _ => Scale { field: SECOND.field, pixels: [grid.width as f32, grid.height as f32], step: grid.step as f32 },
        };
        let shape = game.shape(land.width, land.height);
        let nodes = shape.nodes();
        let mut second = Second {
            game, scale, shape, cast,
            landscape: land.landscape,
            signs: choice.signs,
            stamp: 0,
            heights: Vec::new(),
            lifts: vec![0.0; nodes],
            terrains: vec![[0; 2]; nodes],
            roads: vec![[None; 3]; nodes],
            stones: vec![[0; 4]; nodes],
            levels: Vec::new(),
            ends: [0.0; 2],
            houses: Table::default(),
            bridges: Table::default(),
            piles: Table::default(),
            soils: Table::default(),
            plots: vec![Plot::default(); nodes],
            grown: Vec::new(),
            flags: vec![0; nodes],
            lying: Table::default(),
            posts: vec![Vec::new(); shape.rows as usize],
            sums: vec![0; shape.rows as usize],
            marked: vec![false; nodes],
            learnt: true,
            fog: Vec::new(),
            hidden: Vec::new(),
            flat: middle((0..land.heights.len()).map(|i| land.lift_of(i)).collect()),
            known: None,
            new: true,
        };
        second.see(land);
        let mut heights = vec![0.0; nodes];
        let mut cover = vec![[wusel_land::Ground::Meadow; 2]; nodes];
        for (from, node) in second.nodes(land) {
            let i = shape.index(node);
            heights[i] = second.rise(land, from);
            cover[i] = land.terrains[from].map(|id| second.game.ground(land.landscape, id));
        }
        second.remember(land);
        let tree = |t: &&Thing| matches!(t.what, Told::Nature(NatureInfo::Tree { phase: TreePhase::Grown | TreePhase::Young { .. }, .. }, _));
        let woods: Vec<Node> = scene.things.iter().filter(tree).map(|t| second.node(t.x, t.y)).collect();
        let mut made = Land::new(shape, heights, Cover::Triangles(cover), &woods);
        if let Some((change, _)) = second.differs(scene, 0..land.height.into(), stock) {
            change(&mut made);
        }
        (second, made)
    }

    pub fn scale(&self) -> Scale {
        self.scale
    }

    /// How much larger the ground is painted than in the fourth game, and how it looks.
    pub fn large(land: &scene::Land) -> (f32, Country) {
        (if Game::of(land) == Game::First { 1.0 } else { 1.6 }, land.landscape.into())
    }

    /// Of a field and a row in the pictures of houses: not those of [`Self::scale`] in the land of another game.
    pub fn pixels(&self) -> [f32; 2] {
        if self.game == Game::First { FIRST.pixels } else { SECOND.pixels }
    }

    fn country(&self) -> Country {
        self.landscape.into()
    }

    /// All nodes: their number in the scene, and where they are here.
    fn nodes(&self, land: &scene::Land) -> impl Iterator<Item = (usize, Node)> + use<> {
        let (game, shape, wide) = (self.game, self.shape, i32::from(land.width));
        (0..land.heights.len()).map(move |i| (i, game.node(&shape, (i as i32 % wide, i as i32 / wide))))
    }

    pub fn node(&self, x: u16, y: u16) -> Node {
        self.game.node(&self.shape, (i32::from(x), i32::from(y)))
    }

    /// Nodes, as the scene counts them, where something grows or lies that nobody has a model of.
    pub fn gaps(&self) -> impl Iterator<Item = (u16, u16)> + use<'_> {
        let columns = self.shape.columns as usize;
        let bare = self.plots.iter().enumerate().filter(|(_, plot)| plot.told.is_some() && plot.put.is_empty());
        bare.map(move |(i, _)| {
            let (x, y) = self.game.told(&self.shape, ((i % columns) as i32, (i / columns) as i32));
            (x as u16, y as u16)
        })
    }

    /// How far a node is lifted, as far as the player may know.
    fn lift(&self, land: &scene::Land, node: usize) -> f32 {
        if self.hidden.get(node) == Some(&true) { self.flat } else { land.lift_of(node) }
    }

    fn rise(&self, land: &scene::Land, node: usize) -> f32 {
        self.lift(land, node) / land.grid.step as f32 * self.scale().rise()
    }

    fn remember(&mut self, land: &scene::Land) {
        self.lifts = (0..land.heights.len()).map(|i| self.lift(land, i)).collect();
        self.heights.clone_from(&land.heights);
        self.terrains.clone_from(&land.terrains);
    }

    /// Takes over what the player knows of the land.
    fn see(&mut self, land: &scene::Land) {
        self.fog.clone_from(&land.fog);
        let mut known = vec![255; self.shape.nodes()];
        for (from, node) in self.nodes(land) {
            known[self.shape.index(node)] = match self.fog.get(from).copied().unwrap_or_default() {
                Fog::Unseen => 0,
                Fog::Seen => 128,
                Fog::Visible => 255,
            };
        }
        // (the nodes next to those that are known shape the slopes there)
        let around = [(0, 0), (1, 0), (1, 1), (0, 1), (-1, 0), (-1, -1), (0, -1)];
        let hidden = |(c, r): Node| around.iter().all(|(dc, dr)| known[self.shape.index((c + dc, r + dr))] == 0);
        self.hidden = self.nodes(land).map(|(_, node)| hidden(node)).collect();
        self.known = Some(known);
        self.learnt = true;
    }

    fn by(&self, nation: Nation) -> Folk {
        let folk = folk(nation);
        self.cast.iter().find(|(f, _)| *f == folk).map_or(folk, |(_, by)| *by)
    }

    /// Tells the stage what is there at the time of the scene, and gives the land the form it has by then. In other
    /// `rows` of the scene than these, trees, stones and whatever else stands still may be left out: it stays as it was.
    pub fn show(&mut self, scene: &Scene, rows: Range<usize>, terrain: &mut Terrain, crowd: &mut Crowd, stage: &mut Stage) {
        self.stamp = self.stamp.wrapping_add(1);
        if !same(&self.fog, &scene.land.fog, |fog| [*fog as u8]) {
            self.see(&scene.land);
        }
        let mut bridges: Table<u32, [Option<bool>; 3]> = Table::default();
        for bridge in &scene.land.bridges {
            let index = self.shape.index(self.node(bridge.x, bridge.y)) as u32;
            bridges.entry(index).or_default()[usize::from(bridge.way.min(2))] = Some(bridge.busy);
        }
        if bridges != self.bridges {
            self.bridges = bridges;
            self.learnt = true;
        }
        self.follow(scene, rows.clone(), terrain, &stage.stock);
        let ground = Ground(terrain.land());
        stage.begin(scene.time as f32 / 1e3);
        for (i, thing) in scene.things.iter().enumerate() {
            let other = scene.others.get(i);
            let node = self.node(thing.x, thing.y);
            let index = self.shape.index(node);
            let fog = scene.land.fog.get(scene.land.index(thing.x, thing.y)).copied().unwrap_or_default();
            if fog == Fog::Unseen {
                continue;
            }
            let owner = scene.players.get(usize::from(thing.player)).map_or(PLAYER, |p| p.color);
            let who = (thing.number > 0).then(|| thing.number.into());
            let at = Here { node, index, at: self.shape.place(node), owner, who, seen: fog == Fog::Visible };
            match thing.what {
                Told::Building(info) => self.building(stage, ground, &at, &info, other),
                Told::Fire(info) => {
                    let nation = scene.players.get(usize::from(thing.player)).map_or(Nation::Romans, |p| p.nation);
                    self.fire(stage, &at, self.by(nation), info);
                }
                Told::Flag { goods, .. } => {
                    self.flags[index] = self.stamp;
                    self.flag(stage, ground, &at, std::array::from_fn(|i| lies(goods[i], other, i)));
                }
                Told::Nature(info, way) => self.nature(stage, ground, &at, info, way),
                Told::ShipSite(done) => {
                    let nation = scene.players.get(usize::from(thing.player)).map_or(Nation::Romans, |p| p.nation);
                    stage.dock(Who::Ship(self.by(nation)), Place::new(self.on(&at), 0.0, 1.0).owned(owner), f32::from(done) / 100.0);
                }
                Told::Settler(info, way) if at.seen => self.settler(stage, ground, &at, &info, way),
                Told::Ship(info, way) if at.seen => self.ship(stage, ground, &at, info, way),
                _ => {}
            }
        }
        self.shots(scene, stage, ground);
        self.span(stage);
        // (twice as close together as in the other game, and a third smaller)
        let size = if self.game == Game::First { 0.68 } else { 1.0 };
        for (row, posts) in self.posts.iter().enumerate() {
            let aside = |post: &Post| self.aside(post.node).filter(|_| post.there);
            let key = posts.iter().fold(self.sums[row], |key, post| digest((key, aside(post).map(|by| by.map(f32::to_bits)))));
            stage.stand(spot(row, At::Border), key, |stock, puts| {
                for post in posts {
                    let Some(player) = scene.players.get(usize::from(post.owner).wrapping_sub(1)) else { continue };
                    let at = match aside(post) {
                        Some([dx, dz]) => {
                            let [x, z] = self.shape.place((post.node as i32 % self.shape.columns, row as i32));
                            [x + dx, ground.height(x + dx, z + dz), z + dz]
                        }
                        None => post.at,
                    };
                    let land = terrain.land();
                    let sea = land.water(at[0], at[2]).is_some_and(|water| water > land.height(at[0], at[2]) + 0.1);
                    puts.extend(stock.border(at, size, sea, player.color));
                }
            });
        }
        stage.end(crowd);
        self.clear(&scene.land, rows, terrain.land(), &stage.stock, crowd);
        self.new = false;
    }

    /// The bridges.
    fn span(&self, stage: &mut Stage) {
        for (index, ways) in &self.bridges {
            let index = *index as usize;
            let node = (index as i32 % self.shape.columns, index as i32 / self.shape.columns);
            let ends = WAYS.map(|(dc, dr)| self.levels[self.shape.index((node.0 + dc, node.1 + dr))]);
            let key = digest((ways, self.levels[index].to_bits(), ends.map(f32::to_bits)));
            stage.stand(spot(index, At::Bridge), key, |stock, puts| {
                let [x, z] = self.shape.place(node);
                for (way, busy) in ways.iter().enumerate().filter_map(|(way, busy)| Some((way, (*busy)?))) {
                    let Some(kind) = stock.nature(BRIDGES[usize::from(busy)]).first() else { continue };
                    let [dx, dz] = self.shape.place(WAYS[way]);
                    let at = [x + dx / 2.0, (self.levels[index] + ends[way]) / 2.0, z + dz / 2.0];
                    puts.push((*kind, Place::new(at, dz.atan2(dx), dx.hypot(dz) / (2.0 * HALF_BRIDGE))));
                }
            });
        }
    }

    /// How high somebody is who is on a bridge.
    fn on_bridge(&self, node: Node, direction: Direction, part: f32) -> Option<f32> {
        let to = step(direction);
        let next = (node.0 + to.0, node.1 + to.1);
        let (from, way) = match direction {
            Direction::East => (node, 0),
            Direction::SouthEast => (node, 1),
            Direction::SouthWest => (node, 2),
            Direction::West => (next, 0),
            Direction::NorthWest => (next, 1),
            Direction::NorthEast => (next, 2),
        };
        self.bridges.get(&(self.shape.index(from) as u32))?[way]?;
        let [here, there] = [node, next].map(|node| self.levels[self.shape.index(node)]);
        let [dx, dz] = self.shape.place(to);
        Some(here + (there - here) * part + arch(part) * dx.hypot(dz) / (2.0 * HALF_BRIDGE))
    }

    /// Where a border stone on a node has to make room for something, and which way.
    fn aside(&self, node: usize) -> Option<[f32; 2]> {
        if self.flags[node] == self.stamp {
            return Some([-0.9, 0.3]);
        }
        match self.plots[node].told? {
            NatureInfo::Tree { .. } | NatureInfo::Drawn(..) => Some([0.5, 1.0]),
            NatureInfo::Granite { .. } => Some([0.8, 1.6]),
            NatureInfo::Pile(_) | NatureInfo::Ashes => Some([2.6, 2.8]),
            NatureInfo::Decoration(picture) => match self.game.lying(picture)?.sort {
                maps::Sort::Tree => Some([0.5, 1.0]),
                maps::Sort::Rock => Some([0.8, 1.6]),
                maps::Sort::Made => Some([2.6, 2.8]),
                _ => None,
            },
            NatureInfo::Sign { .. } => Some([-0.9, 0.2]),
            _ => None,
        }
    }

    /// What has to be done to the land so that it is as in the scene, and around which nodes it changes, and how far.
    fn differs(&mut self, scene: &Scene, rows: Range<usize>, stock: &Stock) -> Option<(impl Fn(&mut Land) + Send + 'static + use<>, Vec<(Node, i32)>)> {
        let (told, shape, stamp) = (&scene.land, self.shape, self.stamp);
        let mut raised = Vec::new();
        let mut turned = Vec::new();
        let mut moved: Vec<(Node, i32)> = Vec::new();
        let higher = |i: usize| self.lift(told, i) != self.lifts[i];
        // (each picture asks, so what is quickly compared comes first)
        let as_before = same(&self.terrains, &told.terrains, |two| *two) && self.heights == told.heights && told.lift.is_empty() && !self.learnt;
        if !as_before && (self.terrains != told.terrains || (0..self.lifts.len()).any(higher)) {
            for (from, node) in self.nodes(told) {
                if higher(from) {
                    raised.push((node, self.rise(told, from)));
                    moved.push((node, 2));
                }
                if self.terrains[from] != told.terrains[from] {
                    turned.push((node, told.terrains[from].map(|id| self.game.ground(self.landscape, id))));
                    moved.push((node, 2));
                }
            }
            self.remember(told);
        }

        // Roads, and the yards of houses
        let mut ways = [Vec::new(), Vec::new()];
        if !same(&self.roads, &told.roads, |roads| roads.map(|kind| kind.map_or(0, |kind| kind as u8))) {
            let wide = across(self.game);
            for (from, node) in self.nodes(told) {
                for (i, to) in WAYS.into_iter().enumerate() {
                    // (nothing is trodden on the water)
                    let [was, is] = [&self.roads, &told.roads].map(|r| r[from][i].filter(|k| *k != RoadKind::Boat));
                    let ([x, z], [dx, dz]) = (shape.place(node), shape.place(to));
                    // (one for donkeys is paved and a little broader)
                    let way = |kind| {
                        let paved = kind == RoadKind::Upgraded;
                        Path { from: [x, z], to: [x + dx, z + dz], wide: if paved { wide * 1.25 } else { wide }, paved }
                    };
                    if was != is {
                        ways[0].extend(was.map(way));
                        ways[1].extend(is.map(way));
                        moved.extend([(node, 1), ((node.0 + to.0, node.1 + to.1), 1)]);
                    }
                }
            }
            self.roads.clone_from(&told.roads);
        }
        let mut yards = [Vec::new(), Vec::new()];
        let game = self.game;
        for thing in &scene.things {
            let node = self.node(thing.x, thing.y);
            let index = shape.index(node) as u32;
            match thing.what {
                Told::Building(info) => {
                    let kind = (self.by(info.nation), looks(self.game, &info));
                    if self.houses.get(&index).is_none_or(|h| h.kind != kind)
                        && let Some((home, fit)) = self.fit(stock, kind).or_else(|| self.fit(stock, (kind.0, stands(self.game, info.kind, info.stage))))
                    {
                        // (another one stands there now)
                        yards[0].extend(self.houses.remove(&index).and_then(|h| h.yard));
                        let owner = scene.players.get(usize::from(thing.player)).map_or(PLAYER, |p| p.color);
                        let size = match info.kind {
                            Building::Headquarters | Building::Fortress | Building::Harbor | Building::Farm | Building::PigFarm | Building::DonkeyBreeding => 2,
                            Building::Woodcutter | Building::Fishery | Building::Quarry | Building::Forester | Building::Hunter | Building::Barracks | Building::Guardhouse | Building::LookoutTower | Building::Well => 0,
                            Building::GraniteMine | Building::CoalMine | Building::IronMine | Building::GoldMine => 0,
                            _ => 1,
                        };
                        self.houses.insert(index, Stood { stamp, kind, home, fit, yard: None, owner, size });
                    }
                    if let Some(stood) = self.houses.get_mut(&index) {
                        stood.stamp = stamp;
                        if stood.yard.is_none() && info.stage != Built::Levelling {
                            let mut yard = yard(self.game, &shape, node, &stood.fit);
                            if self.game == Game::First {
                                // No water is lifted with the ground, and no mountain is cut off above a mine
                                let wet = |step: Node| {
                                    let (c, r) = game.told(&shape, (node.0 + step.0, node.1 + step.1));
                                    let there = told.terrains[r as usize * usize::from(told.width) + c as usize];
                                    there.iter().any(|id| game.ground(self.landscape, *id).wet())
                                };
                                let near = (-6..=6).flat_map(|r| (-6..=6).map(move |c| (c, r))).filter(|step| wet(*step));
                                let shore = near.map(|step| shape.place(step)).map(|[x, z]| x.hypot(z) - 1.5 * shape.field).fold(f32::MAX, f32::min);
                                let mine = matches!(info.kind, Building::GraniteMine | Building::CoalMine | Building::IronMine | Building::GoldMine);
                                yard.level = if mine { yard.wide } else { yard.level.min(shore / 1.8).max(yard.wide) };
                            }
                            stood.yard = Some(yard);
                            yards[1].push(yard);
                            moved.push((node, reach(&shape, &yard)));
                        }
                    }
                }
                Told::Fire(_) => drop(self.houses.get_mut(&index).map(|stood| stood.stamp = stamp)),
                Told::Nature(NatureInfo::Pile(_) | NatureInfo::Ashes, _) => {
                    let pile = self.piles.entry(index).or_insert_with(|| {
                        let at = shape.place(node);
                        let yard = Yard { at, wide: PILE, level: PILE, way: at, across: 1.0 };
                        yards[1].push(yard);
                        moved.push((node, 2));
                        (stamp, yard)
                    });
                    pile.0 = stamp;
                }
                // In the first game nothing but straw is left on the earth of a field
                Told::Nature(NatureInfo::Decoration(picture), _) if self.game == Game::First && self.game.lying(picture).is_some_and(|w| w.file == maps::STUBBLE) => {
                    let soil = self.soils.entry(index).or_insert_with(|| {
                        let [x, z] = shape.place(node);
                        let soil = Path { from: [x - 0.65, z], to: [x + 0.65, z], wide: 2.2, paved: false };
                        ways[1].push(soil);
                        moved.push((node, 1));
                        (stamp, soil)
                    });
                    soil.0 = stamp;
                }
                _ => {}
            }
        }
        let stays = |node: Node, last: u32| last == stamp || !rows.contains(&(game.told(&shape, node).1 as usize));
        self.piles.retain(|index, (told, yard)| {
            let node = (*index as i32 % shape.columns, *index as i32 / shape.columns);
            let stays = stays(node, *told);
            if !stays {
                yards[0].push(*yard);
                moved.push((node, 2));
            }
            stays
        });
        self.soils.retain(|index, (told, soil)| {
            let node = (*index as i32 % shape.columns, *index as i32 / shape.columns);
            let stays = stays(node, *told);
            if !stays {
                ways[0].push(*soil);
                moved.push((node, 1));
            }
            stays
        });
        self.houses.retain(|index, stood| {
            if stood.stamp != stamp {
                yards[0].extend(stood.yard);
                let far = stood.yard.map_or(4, |yard| reach(&shape, &yard));
                moved.push(((*index as i32 % shape.columns, *index as i32 / shape.columns), far));
            }
            stood.stamp == stamp
        });

        let [old, new] = yards;
        let [untrodden, trodden] = ways;
        if raised.is_empty() && turned.is_empty() && old.is_empty() && new.is_empty() && untrodden.is_empty() && trodden.is_empty() {
            return None;
        }
        let change = move |land: &mut Land| {
            land.raze(&old);
            land.untread(&untrodden);
            land.raise(&raised);
            for (node, to) in &turned {
                land.turn(*node, *to);
            }
            land.build(&new);
            land.tread(&trodden);
        };
        Some((change, moved))
    }

    /// Brings the land to where the scene is.
    fn follow(&mut self, scene: &Scene, rows: Range<usize>, terrain: &mut Terrain, stock: &Stock) {
        let (told, shape) = (&scene.land, self.shape);
        let moved = self.differs(scene, rows, stock).map(|(change, moved)| {
            terrain.change(change);
            moved
        });
        let moved = moved.unwrap_or_default();
        let land = terrain.land();
        let ground = Ground(land);
        let level = |i: usize| {
            let [x, z] = shape.place((i as i32 % shape.columns, i as i32 / shape.columns));
            ground.height(x, z)
        };
        if self.new {
            self.levels = (0..shape.nodes()).map(level).collect();
        } else {
            for ((c, r), far) in &moved {
                for (dc, dr) in (-far..=*far).flat_map(|dr| (-far..=*far).map(move |dc| (dc, dr))) {
                    let i = shape.index((c + dc, r + dr));
                    self.levels[i] = level(i);
                    // (what grows by itself may not be there any longer, or may stand higher)
                    if self.plots[i].told.is_none() {
                        self.plots[i].level = f32::NAN;
                        self.grown.push(i as u32);
                    }
                }
            }
        }
        if self.new || !moved.is_empty() {
            self.ends = self.levels.iter().fold([f32::MAX, f32::MIN], |[low, high], l| [low.min(*l), high.max(*l)]);
        }
        if self.new || self.learnt || !same(&self.stones, &told.stones, |stones| *stones) || !moved.is_empty() {
            self.stones.clone_from(&told.stones);
            self.learnt = false;
            self.mark(told, ground);
        }
    }

    /// Puts the stones where the border is: on the nodes and halfway between them, but beside the roads.
    fn mark(&mut self, told: &scene::Land, ground: Ground) {
        let shape = self.shape;
        self.posts.iter_mut().for_each(Vec::clear);
        self.marked.fill(false);
        // To the east, the south-east and the south-west, and how each looks from the other end
        let next = |(c, r): Node, way: usize| (c + WAYS[way].0, r + WAYS[way].1);
        let mut roads = vec![0u8; shape.nodes()];
        let mut unseen = vec![false; shape.nodes()];
        for (from, node) in self.nodes(told) {
            unseen[shape.index(node)] = told.fog.get(from) == Some(&Fog::Unseen);
            for way in (0..3).filter(|way| told.roads[from][*way].is_some()) {
                roads[shape.index(node)] |= 1 << way;
                roads[shape.index(next(node, way))] |= 8 << way;
            }
        }
        for (index, ways) in &self.bridges {
            let (index, columns) = (*index as usize, shape.columns);
            for way in (0..3).filter(|way| ways[*way].is_some()) {
                roads[index] |= 1 << way;
                roads[shape.index(next((index as i32 % columns, index as i32 / columns), way))] |= 8 << way;
            }
        }
        let room = across(self.game) / 2.0 + 0.45;
        for (from, node) in self.nodes(told) {
            let index = shape.index(node);
            for (which, owner) in told.stones[from].into_iter().enumerate().filter(|(_, owner)| *owner != 0) {
                let (c, r) = (index as i32 % shape.columns, index as i32 / shape.columns);
                let [mut x, mut z] = shape.place((c, r));
                let mut aside = (roads[index] != 0).then(|| off_the_roads(roads[index]));
                if let Some(way) = which.checked_sub(1) {
                    let to = next((c, r), way);
                    // (nothing halfway to land nobody has seen)
                    if unseen[shape.index(to)] {
                        continue;
                    }
                    let [east, south] = shape.place(to);
                    aside = (roads[index] >> way & 1 != 0).then(|| [(z - south) / shape.field, (east - x) / shape.field]);
                    [x, z] = [(x + east) / 2.0, (z + south) / 2.0];
                }
                if let Some([dx, dz]) = aside {
                    [x, z] = [x + dx * room, z + dz * room];
                }
                self.marked[index] |= which == 0;
                let at = [x, ground.height(x, z), z];
                self.posts[r as usize].push(Post { node: index, there: which == 0, at, owner });
            }
        }
        for (sum, posts) in self.sums.iter_mut().zip(&self.posts) {
            *sum = posts.iter().fold(posts.len() as u64, |sum, post| digest((sum, post.owner, post.at.map(f32::to_bits))));
        }
    }

    /// The model of a house, and how it stands there. One that is not among the pictures of the old game is as
    /// large as its models usually are there, and what stands in for one as large as whatever is like it.
    fn fit(&self, stock: &Stock, (folk, house): (Folk, House)) -> Option<(usize, Fit)> {
        let home = stock.home(folk, house)?;
        let Dwelling { home: model, shown, .. } = &stock.homes[home];
        let old = Old::new(self.pixels(), self.shape.field);
        let kind = |house| kinds(self.game).iter().find(|k| k.house == house);
        if *shown == house && kind(house).is_none() && self.game == Game::Second {
            return Some((home, Fit::usual(&old, model)));
        }
        let kind = house.chain().chain([House::Storehouse]).find_map(kind)?;
        Some((home, Fit::new(self.game, &old, kind, model)))
    }

    /// Where a house stands.
    fn place(&self, stock: &Stock, node: Node, stood: &Stood) -> Place {
        let [x, z] = self.shape.place(node);
        let level = self.levels[self.shape.index(node)];
        // (its yard is as high as its middle; before there is one, as high as its node)
        let place = Place::new([x + stood.fit.off[0], level, z + stood.fit.off[1]], stock.homes[stood.home].home.turn, stood.fit.scale);
        if self.country() == Country::Winter { place.snowy() } else { place }
    }

    /// Where one goes in, a little behind the door, seen from a node.
    fn door(&self, stage: &Stage, node: Node) -> Option<[f32; 2]> {
        let stood = self.houses.get(&(self.shape.index(node) as u32))?;
        let home = &stage.stock.homes[stood.home].home;
        let place = self.place(&stage.stock, node, stood);
        let [x, y, z] = home.entry;
        let [dx, _, dz] = place.on([x, y, z - 0.7]);
        let [x, z] = self.shape.place(node);
        // (from node to node over the edge of the world)
        Some([dx - x, dz - z])
    }

    fn on(&self, here: &Here) -> [f32; 3] {
        [here.at[0], self.levels[here.index], here.at[1]]
    }

    fn building(&self, stage: &mut Stage, ground: Ground, here: &Here, info: &BuildingInfo, other: Option<&Foreign>) {
        let Some(stood) = self.houses.get(&(here.index as u32)) else { return };
        let place = self.place(&stage.stock, here.node, stood);
        let one = |place: usize| lies(info.heap[place], other, place).map(|ware| (ware, 1));
        let mut seen = Seen { goods: [one(0), one(1), one(2), None], ..Seen::new(spot(here.index, At::House), stood.home, place, here.owner) };
        match info.stage {
            Built::Levelling => {
                // Something is going to be there
                let at = self.on(here);
                let key = digest(at.map(f32::to_bits));
                stage.stand(spot(here.index, At::Heap), key, |stock, puts| puts.extend(stock.sign(Found::Nothing, 0).map(|kind| (kind, Place::new(at, 0.0, 1.0)))));
                return;
            }
            Built::Construction { boards, stones, frame, walls } => {
                seen.state = State::Rising { frame: f32::from(frame) / 100.0, walls: f32::from(walls) / 100.0 };
                let lies = |ware, many: u8| (many > 0).then_some((ware, many.min(6)));
                seen.goods = [lies(Ware::Boards, boards), lies(Ware::Stones, stones), None, None];
            }
            Built::Finished | Built::Tent => {
                let soldiers = matches!(info.kind, Building::Barracks | Building::Guardhouse | Building::Watchtower | Building::Fortress);
                seen.open = info.door_open && here.seen;
                seen.lively = if info.staffed { f32::from(info.productivity) / 100.0 } else { 0.0 };
                seen.soldiers = match info.border.filter(|_| soldiers) {
                    Some(border) => Some((
                        info.soldiers,
                        Some(match border {
                            BorderDistance::Far => 0,
                            BorderDistance::Middle => 1,
                            BorderDistance::Near | BorderDistance::Harbor => 2,
                        }),
                    )),
                    // (what flies flags of its own needs none beside the door)
                    None if info.kind == Building::Headquarters && stage.stock.homes[stood.home].home.flags.is_empty() => Some((5, None)),
                    None => None,
                };
                seen.stopped = info.stopped;
                // (without a board there is still the sign of the 10th Anniversary)
                let signs = self.signs || info.stopped && !stage.stock.has_board();
                if here.seen {
                    let work = info.work.or(match info.catapult {
                        Catapult::Aiming { progress, .. } => Some(progress),
                        _ => None,
                    });
                    seen.work = work.map(seconds).map(|(since, long)| (since, long.unwrap_or(1.0)));
                    seen.worker = stage.stock.homes[stood.home].house.trade().map(|trade| Who::Person(self.by(info.nation), trade));
                    seen.tells = match info.stopped {
                        _ if !signs => None,
                        true if soldiers => Some(Puff::NoCoins),
                        true => Some(Puff::Stopped),
                        false if soldiers && info.border.is_none() => Some(Puff::NoSoldiers),
                        false if info.staffed && info.work.is_none() && info.productivity <= 25 && !soldiers => Some(Puff::Asleep),
                        false => None,
                    };
                }
                if let Some(expedition) = info.expedition {
                    let lies = |ware, many: u8| (many > 0).then_some((ware, many.min(6)));
                    seen.goods = [lies(Ware::Boards, expedition.boards), lies(Ware::Stones, expedition.stones), None, None];
                    if expedition.builder && here.seen {
                        let (at, turn) = self.before(stage, here.node, [-14.0, 0.0]);
                        stage.person(&Actor::new(Who::Person(self.by(info.nation), Trade::Builder), at, turn + std::f32::consts::PI, here.owner), ground);
                    }
                }
            }
        }
        stage.house(&seen);
    }

    /// `folk`: whose house it was, if nobody has seen it.
    fn fire(&self, stage: &mut Stage, here: &Here, folk: Folk, info: FireInfo) {
        let since = info.progress.done as f32 / 1e3;
        let Some(stood) = self.houses.get(&(here.index as u32)) else {
            let turn = stage.stock.homes.first().map_or(0.0, |h| h.home.turn);
            let place = Place::new(self.on(here), turn, 1.0);
            let key = digest(place.at.map(f32::to_bits));
            burns(stage, here, place.at, usize::from(info.large), info);
            return stage.stand(spot(here.index, At::Ruin), key, |stock, puts| puts.extend(stock.ruin(folk, &place, usize::from(info.large))));
        };
        let place = self.place(&stage.stock, here.node, stood);
        let sinking = since * crate::stage::SINKS < 1.0;
        if sinking {
            stage.house(&Seen { state: State::Sinking(since), ..Seen::new(spot(here.index, At::House), stood.home, place, stood.owner) });
        }
        let (folk, size) = (stood.kind.0, stood.size);
        burns(stage, here, place.at, size, info);
        // (its walls are gone before all of its ruin is to be seen)
        if since * crate::stage::SINKS > 0.7 {
            stage.stand(spot(here.index, At::Ruin), digest(place.at.map(f32::to_bits)), |stock, puts| puts.extend(stock.ruin(folk, &place, size)));
        }
    }

    fn flag(&self, stage: &mut Stage, ground: Ground, here: &Here, goods: [Option<Ware>; 8]) {
        let at = self.on(here);
        let goods = if here.seen { goods } else { [None; 8] };
        let key = digest((at.map(f32::to_bits), here.owner, goods.map(|g| g.map(|g| g as u8))));
        let owner = here.owner;
        stage.stand(spot(here.index, At::Flag), key, |stock, puts| {
            puts.extend(stock.flag(at, owner));
            // One heap for each kind of ware, always at the same place if that is free
            let mut heaps: [Option<(Ware, usize)>; 6] = [None; 6];
            for ware in goods.into_iter().flatten() {
                let first = ware as usize * 5 % 6;
                let heap = (0..6).map(|i| (first + i) % 6).find(|h| heaps[*h].is_none_or(|(w, many)| w == ware && many < 6));
                if let Some(heap) = heap {
                    let (_, many) = heaps[heap].get_or_insert((ware, 0));
                    puts.extend(stock.ware(ware, (*many, heap), [at[0], at[2]], |x, z| ground.height(x, z)));
                    *many += 1;
                }
            }
        });
    }

    fn nature(&mut self, stage: &mut Stage, ground: Ground, here: &Here, info: NatureInfo, way: Option<Way>) {
        if let NatureInfo::Animal { species, direction, pose, fading } = info {
            if here.seen {
                let who = Who::Beast(beast(species));
                let (at, turn) = self.on_way(stage, here, direction, way);
                let actor = Actor { id: here.who, ..Actor::new(who, at, turn, here.owner) };
                let actor = match pose {
                    AnimalPose::Stand => actor,
                    AnimalPose::Walk { .. } => actor.doing(Doing::Walk, 0.0, None),
                    AnimalPose::Dead => actor.doing(Doing::Die, 0.0, None),
                };
                let left = 1.0 - fading.map_or(0.0, Progress::fraction);
                stage.person(&Actor { size: left.max(0.05), ..actor }, ground);
            }
            return;
        }
        let level = self.levels[here.index];
        let at = [here.at[0], level, here.at[1]];
        let which = here.index as u32;
        if let NatureInfo::Tree { kind, phase: phase @ (TreePhase::Falling(_) | TreePhase::Lying) } = info {
            // It falls over somewhere, and then the earth has it back
            if self.plots[here.index].told.is_some() {
                self.grown.push(which);
            }
            let what = self.tree(kind);
            let (since, long, sunk) = match phase {
                TreePhase::Falling(progress) => (progress.done as f32 / 1e3, progress.length as f32 / 1e3, 0.0),
                _ => {
                    let time = stage.time();
                    let (_, from) = *self.lying.entry(which).and_modify(|l| l.0 = self.stamp).or_insert((self.stamp, time));
                    (1e3, 1.0, (time - from).max(0.0))
                }
            };
            if let Some((kind, mut place)) = wild::put(stage.stock.nature(what.file), &what, which, at, self.country()) {
                let (angle, side) = (falls(since, long), wusel_land::chance(which * 31 + 7) * std::f32::consts::TAU);
                place.at[1] -= sunk * 0.5;
                if sunk < 6.0 {
                    stage.leans((kind, place), [angle * side.cos(), angle * side.sin()]);
                }
            }
            return;
        }
        if here.seen
            && info == NatureInfo::Pile(PileInfo::Smouldering)
            && let Some(effect) = stage.air.as_ref().and_then(|air| air.puff(Puff::Smoulder))
        {
            let top = [at[0], level + 2.5, at[2]];
            stage.blows(spot(here.index, At::Pile), Cloud::new(effect, top, 0.0, which));
        }
        let plot = &mut self.plots[here.index];
        plot.stamp = self.stamp;
        if plot.told == Some(info) && plot.level == level {
            return;
        }
        (plot.told, plot.level) = (Some(info), level);
        let put = self.growth(&stage.stock, ground, info, which, at);
        let plot = &mut self.plots[here.index];
        if plot.put != put {
            stage.instead(std::mem::replace(&mut plot.put, put.clone()), put);
        }
    }

    /// Something that grows or lies there and doesn't move, however far it has grown.
    fn growth(&self, stock: &Stock, ground: Ground, info: NatureInfo, which: u32, at: [f32; 3]) -> Vec<Put> {
        let Some(what) = self.grows(info) else { return self.told_by(stock, info, which, at).into_iter().collect() };
        let put = |which, at| wild::put(stock.nature(what.file), &what, which, at, self.country());
        if what.file != maps::STUBBLE {
            return put(which, at).into_iter().collect();
        }
        // (flat as it is, it has to follow the ground)
        let tufts = (0..).zip(maps::tufts()).filter_map(|(i, [dx, dz])| {
            let [x, z] = [at[0] + dx * what.size, at[2] + dz * what.size];
            put(which.wrapping_mul(16).wrapping_add(i), [x, ground.height(x, z), z])
        });
        tufts.collect()
    }

    /// A sign or bones.
    fn told_by(&self, stock: &Stock, info: NatureInfo, which: u32, at: [f32; 3]) -> Option<Put> {
        match info {
            NatureInfo::Sign { found: what, fading } => {
                let (what, much) = what.map_or((Found::Nothing, 0), |(what, much)| (found(what), much / 3));
                let left = 1.0 - 0.9 * (fading.map_or(0.0, Progress::fraction) * 8.0).floor() / 8.0;
                Some((stock.sign(what, much.min(2))?, Place::new(at, 0.0, left)))
            }
            NatureInfo::Skeleton { kind } => {
                let turn = wusel_land::chance(which * 13 + 5) * std::f32::consts::TAU;
                Some((stock.bones(kind.into())?, Place::new(at, turn, 1.0)))
            }
            _ => None,
        }
    }

    fn grows(&self, info: NatureInfo) -> Option<What> {
        // (not another one for every picture)
        let part = |progress: Option<Progress>| (progress.map_or(0.0, Progress::fraction) * 8.0).floor() / 8.0;
        let size = |what: What, size: f32| What { size: what.size * size, ..what };
        let field = |wine, grown: u8, growing| self.game.field(wine, ((f32::from(grown) + part(growing)) / 3.0).min(1.0));
        Some(match info {
            NatureInfo::Tree { kind, phase: TreePhase::Young { size: grown, growing } } => {
                size(self.tree(kind), 0.2 + 0.8 * (f32::from(grown) + part(growing)) / 3.0)
            }
            NatureInfo::Tree { kind, .. } => self.tree(kind),
            NatureInfo::Granite { size, .. } => self.game.granite((f32::from(size) + 0.5) / f32::from(self.game.blocks())),
            NatureInfo::Grain { size, growing, .. } => field(false, size, growing),
            NatureInfo::Vine { size, growing, .. } => field(true, size, growing),
            NatureInfo::GrainWithering { size: grown, progress, .. } => size(field(false, grown, None), 1.0 - 0.9 * part(Some(progress))),
            NatureInfo::VineWithering { size: grown, progress, .. } => size(field(true, grown, None), 1.0 - 0.9 * part(Some(progress))),
            NatureInfo::CutVine { .. } => size(field(true, 0, None), 0.7),
            NatureInfo::Decoration(picture) => self.game.lying(picture)?,
            NatureInfo::Pile(pile) => self.game.pile(burnt(pile)),
            NatureInfo::Ashes => self.game.pile(maps::STAGES - 1),
            // (there they are as large as those of an ox)
            NatureInfo::Drawn(thing, stage) => drawn::grows(thing, stage),
            NatureInfo::Skeleton { .. } if self.game == Game::First => maps::first_object(object::SKELETON)?,
            _ => return None,
        })
    }

    fn tree(&self, kind: u8) -> What {
        kind.checked_sub(RARE_TREES).map_or_else(|| self.game.tree(kind, self.country()), drawn::rare)
    }

    /// What isn't there any longer makes room for what grows by itself, unless something is in its way.
    fn clear(&mut self, told: &scene::Land, rows: Range<usize>, land: &Land, stock: &Stock, crowd: &mut Crowd) {
        let (stamp, shape, country) = (self.stamp, self.shape, self.country());
        let mut look = std::mem::take(&mut self.grown);
        if self.new {
            look = (0..shape.nodes() as u32).collect();
        } else {
            let wide = usize::from(told.width);
            let here = (rows.start * wide..rows.end * wide).map(|i| shape.index(self.node((i % wide) as u16, (i / wide) as u16)));
            look.extend(here.filter(|i| self.plots[*i].told.is_some()).map(|i| i as u32));
        }
        let mut changes = [Vec::new(), Vec::new()];
        for index in look {
            let i = index as usize;
            let (plot, level) = (&mut self.plots[i], self.levels[i]);
            if plot.stamp != stamp && (plot.told.is_some() || plot.level != level || self.new) {
                let node = (i as i32 % shape.columns, i as i32 / shape.columns);
                let [x, z] = shape.place(node);
                let put = maps::sown(land, node, country).and_then(|what| wild::put(stock.nature(what.file), &what, index, [x, level, z], country));
                changes[0].append(&mut plot.put);
                changes[1].extend(put);
                *plot = Plot { stamp: 0, told: None, level, put: put.into_iter().collect() };
            }
        }
        let [old, new] = changes;
        if !(old.is_empty() && new.is_empty()) {
            crowd.instead(&old, &new);
        }
        self.lying.retain(|_, (last, _)| *last == stamp);
    }

    /// Where somebody is who may be on the way to the next node, and which way he looks.
    fn on_way(&self, stage: &Stage, here: &Here, direction: Direction, way: Option<Way>) -> ([f32; 2], f32) {
        let ([x, z], to) = (here.at, step(direction));
        let [mut dx, mut dz] = self.shape.place(to);
        match way {
            None => (here.at, towards([dx, dz])),
            Some(Way::FromDoor(offset)) => {
                let (at, turn) = self.before(stage, here.node, offset);
                // (from one place to the next along the wall)
                let walks = matches!(direction, Direction::East | Direction::West);
                (at, if walks { turn - std::f32::consts::PI + towards([dx, 0.0]) } else { turn })
            }
            Some(Way::ToNext(part)) => {
                let mut from = [0.0; 2];
                if direction == Direction::NorthWest
                    && let Some(door) = self.door(stage, (here.node.0 - 1, here.node.1 - 1))
                {
                    (dx, dz) = (dx + door[0], dz + door[1]);
                } else if direction == Direction::SouthEast
                    && let Some(door) = self.door(stage, here.node)
                {
                    from = door;
                }
                let (part, over) = (part.clamp(0.0, 1.0), [dx - from[0], dz - from[1]]);
                ([x + from[0] + over[0] * part, z + from[1] + over[1] * part], towards(over))
            }
        }
    }

    /// In front of a house, by the pixels of the old picture from its door; and which way to turn to look at
    /// it.
    fn before(&self, stage: &Stage, node: Node, [px, py]: [f32; 2]) -> ([f32; 2], f32) {
        let [x, z] = self.shape.place(node);
        let Some(stood) = self.houses.get(&(self.shape.index(node) as u32)) else {
            let each = self.shape.field / self.pixels()[0];
            return ([x + px * each, z + py * each], std::f32::consts::PI);
        };
        let place = self.place(&stage.stock, node, stood);
        let [low, high] = stage.stock.homes[stood.home].home.ends;
        let (middle, half) = ((low[0] + high[0]) / 2.0, (high[0] - low[0]) / 2.0);
        let [x, _, z] = place.on([middle + px / 20.0 * 0.7 * half, 0.0, high[2] + 0.6 / place.size]);
        ([x, z], place.turn + std::f32::consts::PI)
    }

    fn settler(&self, stage: &mut Stage, ground: Ground, here: &Here, info: &SettlerInfo, way: Option<Way>) {
        use std::f32::consts::{FRAC_PI_2, PI};
        let folk = self.by(info.nation);
        let (drawn, tool) = match info.clothes {
            Some(Clothes::Trade { trade, .. }) => (Some(drawn::trade(trade)), drawn::tool(trade)),
            _ => (None, None),
        };
        let pack = match info.clothes {
            Some(Clothes::Beast(beast)) => Some(Who::Beast(pack(beast))).filter(|who| stage.cast.body(*who).is_some()),
            _ => None,
        };
        let who = match info.person {
            Person::Worker(_) | Person::Carrier { .. } if drawn.is_some() => Who::Person(folk, drawn.unwrap_or(Trade::Helper)),
            Person::Worker(job) => Who::Person(folk, trade(job)),
            Person::Carrier { .. } | Person::Boat => Who::Person(folk, Trade::Carrier),
            Person::Donkey => pack.unwrap_or(Who::Donkey),
        };
        let ([x, z], turn) = self.on_way(stage, here, info.direction, way);
        let beside = |dx: f32, dz: f32| ([x + dx, z + dz], towards([-dx, -dz]));
        let boat = matches!(info.person, Person::Boat);
        let (mut at, mut looks) = ([x, z], turn);
        let (doing, since, long) = match info.pose {
            Pose::Stand if boat => (Doing::Float, 0.0, None),
            Pose::Walk { .. } if boat => (Doing::Row, 0.0, None),
            Pose::Stand => (Doing::Stand, 0.0, None),
            Pose::Walk { .. } => (Doing::Walk, 0.0, None),
            // (on the water nobody reads a book)
            Pose::Idle { .. } if boat => (Doing::Float, 0.0, None),
            Pose::Idle { number, progress } => {
                let (since, long) = seconds(progress);
                (Doing::Idle(number as u8), since, long)
            }
            Pose::Work(work, progress) => {
                let (since, long) = seconds(progress);
                let doing = match work {
                    Work::Chop => {
                        (at, looks) = beside(-1.05, 0.25);
                        Doing::Chop
                    }
                    Work::Quarry => {
                        // (at the edge of the heap, however much there is left of it)
                        let left = match self.plots[here.index].told {
                            Some(NatureInfo::Granite { size, .. }) => (f32::from(size) + 1.0) / f32::from(self.game.blocks()),
                            _ => 0.0,
                        };
                        let far = self.game.edge(left);
                        (at, looks) = beside(-0.6 - far * 0.75, 0.4 + far * 0.35);
                        Doing::Quarry
                    }
                    Work::Plant => {
                        (at, looks) = beside(0.0, -0.6);
                        Doing::Plant
                    }
                    Work::Sow => Doing::Sow,
                    Work::Harvest => Doing::Harvest,
                    Work::Fish { .. } => Doing::Fish,
                    Work::Shoot => Doing::Shoot,
                    Work::Gut => {
                        (at, looks) = beside(-0.9, 0.0);
                        Doing::Gut
                    }
                    Work::Dig => Doing::Prospect,
                    Work::Cheer => Doing::Cheer,
                    Work::Level => {
                        // (what he works on is as high as he is)
                        if info.person == Person::Worker(Job::CharBurner) {
                            (at, looks) = beside(-0.7, 3.4);
                        }
                        Doing::Level
                    }
                    Work::Build { .. } => Doing::Build,
                    Work::BuildShip => {
                        (at, looks) = beside(0.4, 2.3);
                        Doing::BuildShip
                    }
                };
                (doing, since, long)
            }
            Pose::Fight { left, act, progress } => {
                let (since, long) = seconds(progress);
                let side = if left { -1.0 } else { 1.0 };
                let apart = if act == Fight::StepApart { progress.fraction() } else { 1.0 };
                (at, looks) = ([x + 0.8 * apart * side, z], if left { -FRAC_PI_2 } else { FRAC_PI_2 });
                match act {
                    Fight::StepApart => (Doing::Stand, 0.0, None),
                    Fight::Attack => (Doing::Attack, since, long),
                    Fight::Parry(_) => (Doing::Parry, since, long),
                    Fight::Hit { .. } => (Doing::Struck, since, long),
                    Fight::Die => (Doing::Die, since, long),
                }
            }
        };
        let actor = Actor::new(who, at, looks.rem_euclid(2.0 * PI), here.owner).doing(doing, since, long).holds(info.carrying.map(ware).or(info.load.map(drawn::ware))).tool(tool);
        let above = match way {
            Some(Way::ToNext(part)) => self.on_bridge(here.node, info.direction, part.clamp(0.0, 1.0)),
            _ => None,
        };
        let up = above.map_or(0.0, |level| level - ground.height(at[0], at[1]));
        stage.person(&Actor { id: here.who, up, ..actor }, ground);
    }

    fn ship(&self, stage: &mut Stage, ground: Ground, here: &Here, info: ShipInfo, way: Option<Way>) {
        let (at, turn) = self.on_way(stage, here, info.direction, way);
        let holds = match info {
            _ if info.expedition => Some(Ware::Expedition),
            _ if info.loaded => Some(Ware::Cargo),
            _ => None,
        };
        let doing = if info.sailing { Doing::Walk } else { Doing::Stand };
        let ship = Actor::new(Who::Ship(self.by(info.nation)), at, turn, here.owner).doing(doing, 0.0, None).holds(holds);
        stage.person(&Actor { id: here.who, ..ship }, ground);
    }

    /// The stones of catapults.
    fn shots(&self, scene: &Scene, stage: &mut Stage, ground: Ground) {
        for shot in &scene.shots {
            let [from, to] = [shot.from, shot.to].map(|(x, y)| self.shape.place(self.node(x, y)));
            let key = digest((shot.from, shot.to));
            let flying = shot.bursting.is_none();
            let part = if flying { shot.flight.fraction() } else { 1.0 };
            let [x, z] = [0, 1].map(|i| from[i] + (to[i] - from[i]) * part);
            let far = (to[0] - from[0]).hypot(to[1] - from[1]);
            let up = 4.0 * part * (1.0 - part) * far * 0.35 + 2.5 * (1.0 - part);
            let at = [x, ground.height(x, z) + up, z];
            let puff = stage.air.as_ref().and_then(|air| air.puff(if flying { Puff::Shot } else { Puff::Hit }));
            if let Some(effect) = puff {
                stage.blows(digest((key, flying)), Cloud::new(effect, at, 0.0, key as u32));
            }
            let stone = What { size: 0.3, left: Some(0.0), sort: Sort::Rock, file: "heap" };
            if let Some(put) = wild::put(stage.stock.nature(stone.file), &stone, key as u32, at, Country::Green).filter(|_| flying) {
                stage.leans(put, [part * 9.0, part * 5.0]);
            }
        }
    }
}

/// Where something is.
struct Here {
    node: Node,
    index: usize,
    at: [f32; 2],
    owner: [u8; 3],
    /// See [`Actor::id`]
    who: Option<u64>,
    /// Does somebody of the player see it now?
    seen: bool,
}
