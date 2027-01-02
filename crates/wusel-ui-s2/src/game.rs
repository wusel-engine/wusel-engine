//! What the interface has to know about the game. The engine implements
//! [`Game`] on top of a simulation; everything is asked for when a window that
//! shows it is open, so nothing has to be prepared for closed windows.
//!
//! What the player does comes back as [`Action`]s. Those for which
//! [`Action::is_command`] is true change the game and have to go through the
//! network's lockstep, the others concern only this player's screen.

use crate::{item::Act, look::Pic};
use std::sync::Arc;
use wusel_formats_s2::{Image, map::Resource};
pub use crate::kinds::{Building, Good, Job};
pub use wusel_formats_s2::{
    bob::Direction,
    content::{Nation, Size},
};

pub type Color = [u8; 3];

/// A node of the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Point {
    pub x: u16,
    pub y: u16,
}

/// One player's view of a running game.
pub trait Game {
    fn nation(&self) -> Nation;
    /// Played time in seconds.
    fn time(&self) -> u32;
    fn headquarters(&self) -> Option<Point>;
    /// Everything in all stores together.
    fn stock(&self) -> Stock;
    /// Number of finished and of unfinished buildings of a kind.
    fn buildings(&self, kind: Building) -> (u32, u32);
    /// Average of all buildings of a kind in percent, if there is one.
    fn productivity(&self, kind: Building) -> Option<u8>;
    fn settings(&self) -> Settings;
    fn default_settings(&self) -> Settings;
    /// Campaigns allow the buildings one after the other.
    fn may_build(&self, _kind: Building) -> bool {
        true
    }
    /// Whether a place has what this kind needs besides room, such as a tree.
    fn fits(&self, _at: Point, _kind: Building) -> bool {
        true
    }
    /// What the match has beyond the original.
    fn rules(&self) -> Rules {
        Rules::default()
    }
    /// The buildings, goods and people of a match that has others than The Settlers II.
    fn kinds(&self) -> Option<&Kinds> {
        None
    }
    /// What a window shows that only the match knows.
    fn extra(&self, _page: Extra) -> Option<Page> {
        None
    }
    /// What the window of a building shows on its next pages.
    fn more(&self, _at: Point) -> Vec<Page> {
        Vec::new()
    }
    /// More that can be done with a flag or a road, beside the original's buttons for it.
    fn besides(&self, _at: Point) -> Vec<Press> {
        Vec::new()
    }
    /// Where the player can give up, a line of the game's menu. (Only with other [`Self::kinds`].)
    fn gives_up(&self) -> Option<Entry> {
        None
    }
    /// Where the soldiers for an attack are chosen one by one.
    fn attackers(&self, _at: Point) -> Option<Entry> {
        None
    }
    /// Some buildings stay whatever their owner wants. (The headquarters of The Settlers II always does.)
    fn may_demolish(&self, _at: Point) -> bool {
        true
    }
    /// The range of a building's people or soldiers on the map; 0: it has none.
    fn range(&self, _of: Building) -> u16 {
        0
    }
    /// The order in which building sites get their material, when it is not that of their age.
    /// (With [`Rules::build_order`].)
    fn build_order(&self) -> BuildOrder {
        BuildOrder::default()
    }
    /// What can be sent to an ally's store. (With [`Rules::trade`].)
    fn trade(&self, _at: Point) -> Option<Trade> {
        None
    }
    /// Who has how much of what counts. (With [`Rules::economy`].)
    fn economy(&self) -> Option<Economy> {
        None
    }
    /// Whether this player may see the statistics of another one.
    fn shows_statistics(&self, _player: usize) -> bool {
        true
    }
    /// What the computer players that are calculated here think, one page for each.
    fn thoughts(&self) -> Vec<Thoughts> {
        Vec::new()
    }
    fn node(&self, at: Point) -> Node;
    fn house(&self, at: Point) -> Option<House>;
    /// A building of this kind of this player.
    fn first_house(&self, kind: Building) -> Option<Point>;
    /// The next building of the same kind and owner, in any fixed order.
    fn next_house(&self, at: Point) -> Option<Point>;
    /// Index of this player in [`Self::players`].
    fn me(&self) -> usize;
    fn players(&self) -> Vec<Player>;
    /// [`STEPS`] values, oldest first.
    fn statistics(&self, player: usize, of: Statistic, period: Period) -> Vec<u32>;
    /// Goods delivered; [`STEPS`] values, oldest first.
    fn merchandise(&self, of: Merchandise, period: Period) -> Vec<u32>;
    /// Oldest first.
    fn messages(&self) -> Vec<Message>;
    fn ships(&self) -> Vec<Ship>;
    /// Which of [`Self::ships`] a click on a node means: one that waits for orders before others.
    fn ship_at(&self, at: Point) -> Option<usize> {
        let ships = self.ships();
        let there = |waits: bool| ships.iter().position(|s| s.at == at && s.expedition.is_some() == waits);
        there(true).or_else(|| there(false))
    }
    /// The outline map with the wanted layers, and the size of the map in
    /// nodes.
    fn outline(&self, layers: Layers) -> Outline;
    /// What there is at a node, for the first game's map.
    fn sight(&self, _at: Point) -> Sight {
        Sight::default()
    }
    /// The way a road under construction would take on to `to`: directions
    /// and points after its last point.
    fn road(&self, road: &Road, to: Point) -> Option<Vec<(Direction, Point)>>;
    fn mission(&self) -> Option<Mission>;
    /// The goal of the match, if it has one of its own, and how far everybody is: a few short
    /// lines over the land.
    fn goal(&self) -> Vec<String> {
        Vec::new()
    }
    /// What the match wants to know from the player.
    fn asked(&self) -> Option<Asked> {
        None
    }
    /// The lesson that is played.
    fn lesson(&self) -> Option<Lesson> {
        None
    }
    fn saves(&self) -> Vec<Save>;
    /// A name for a new saved game that no other has; empty: the newest one's is used again.
    fn save_name(&self) -> String {
        String::new()
    }
    fn sound(&self) -> Sound;
    /// Pieces of music, and which one is played.
    fn tracks(&self) -> (Vec<String>, Option<usize>);
    /// In matches of the first game: what only it has.
    fn first(&self) -> Option<First> {
        None
    }
    /// Whether the first game's castle can be placed here.
    fn castle_fits(&self, _at: Point) -> bool {
        false
    }
    /// Gold, iron, coal and stone in the ground around, each from 0 (nothing) to 9.
    fn deposits(&self, _at: Point) -> [u8; 4] {
        [0; 4]
    }
    /// How well buildings of a kind are supplied with a good, in percent: nothing if there are
    /// none. The headquarters stands for building sites, the guard house and coins for the gold in
    /// all houses of knights.
    fn supply(&self, _kind: Building, _good: Good) -> Option<u8> {
        None
    }
    /// Land, points for buildings and strength of a player at the same distances, oldest first;
    /// `span`: half an hour, two, ten or fifty.
    fn score(&self, _player: usize, _span: usize) -> Vec<[u32; 3]> {
        Vec::new()
    }
    /// Goods of a kind made in each of the last minutes, oldest first.
    fn made(&self, _good: Good) -> Vec<u32> {
        Vec::new()
    }
    /// Everybody of a kind, those at work included.
    fn everybody(&self, _of: Job) -> u32 {
        0
    }
}

/// What there is in a match with others than the buildings, goods and people of The Settlers II,
/// in the order of the windows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Kinds {
    /// What can be built, by the room it needs.
    pub huts: Vec<Building>,
    pub houses: Vec<Building>,
    pub castles: Vec<Building>,
    pub harbors: Vec<Building>,
    pub mines: Vec<Building>,
    /// In the list of buildings, and those of them in the one of productivity.
    pub buildings: Vec<Building>,
    pub producers: Vec<Building>,
    pub goods: Vec<Good>,
    pub people: Vec<Kept>,
    /// Instead of distribution, transport, tools and military.
    pub adjust: [Entry; 4],
}

/// A button that opens a window only the match knows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Entry {
    /// Entry of the interface's archive.
    pub pic: usize,
    pub name: String,
    pub page: Extra,
}

/// A window only the match knows: which one, and about what.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Extra {
    pub kind: u16,
    pub number: u32,
    pub at: Point,
}

impl Extra {
    /// The kinds from this one on are questions: they come on top of the window that asks, and have
    /// to be answered first. Return is the first answer that closes the window and does something.
    pub const QUESTION: u16 = 1 << 15;

    pub fn is_question(self) -> bool {
        self.kind >= Self::QUESTION
    }
}

/// What such a window shows, one below the other.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Page {
    pub title: String,
    pub lines: Vec<Line>,
}

/// A picture with its name, what can be said about it, and buttons. A line with nothing but words
/// is a headline.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    pub pic: Option<Pic>,
    pub name: String,
    pub words: String,
    pub tone: Tone,
    /// A number with buttons for less and more: [`Act::Nothing`] where there is no less or no more.
    pub count: Option<(String, Act, Act)>,
    pub presses: Vec<Press>,
    /// A field for a text, of which a window has no more than one: [`Self::words`] is what stands there first, what
    /// somebody writes comes back with this order as [`Action::Named`]. `name` is that of its button.
    pub write: Option<Order>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Usual,
    Good,
    Middle,
    Bad,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Press {
    pub pic: Pic,
    pub name: String,
    pub on: bool,
    pub act: Act,
}

/// An order that only the match knows, with the meaning of its numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Order {
    pub kind: u16,
    pub at: Point,
    pub what: u32,
    pub value: i32,
}

/// What the match has beyond the original, as far as the windows show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rules {
    /// Buildings, goods and people of the addons.
    pub charburner: bool,
    pub wine: bool,
    pub leather: bool,
    /// Roads can be made donkey roads.
    pub donkey_roads: bool,
    pub build_order: bool,
    pub trade: bool,
    /// The match is won by collecting goods.
    pub economy: bool,
    /// Whoever plays alone may try things in it ([`Action::TryThings`]).
    pub tries: bool,
    /// [`Military::Defenders`] has no effect.
    pub fixed_defenders: bool,
    /// What can be ordered about the soldiers in a building.
    pub troops: Troops,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Troops {
    #[default]
    Nothing,
    /// The strongest ones can be sent home.
    Strongest,
    /// How many there are of each rank.
    Ranks,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BuildOrder {
    /// By [`Self::order`], not by age.
    pub custom: bool,
    pub order: Vec<Building>,
    pub usual: Vec<Building>,
}

/// An ally's store and what one's own stores could send there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trade {
    pub with: String,
    pub kind: Building,
    pub nation: Nation,
    pub items: Vec<(Kept, u32)>,
}

/// Collecting goods as the aim of a match.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Economy {
    pub goods: Vec<Good>,
    /// What this player has of each.
    pub own: Vec<u32>,
    /// This player's team first.
    pub teams: Vec<Collected>,
    /// Seconds; nothing: without end.
    pub left: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Collected {
    pub colors: Vec<Color>,
    /// Of each good; nothing: not to be known before the end.
    pub amounts: Option<Vec<u32>>,
    /// Which of them are more than anybody else's.
    pub leads: Vec<bool>,
}

/// For those who want to see what a computer player is about to do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Thoughts {
    pub name: String,
    pub lines: Vec<String>,
}

/// What a player has in the first game only.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct First {
    /// No castle yet: the player has to choose a place.
    pub wants_castle: bool,
    /// Of the knights who attack, in percent.
    pub morale: u32,
    /// How many more knights there are swords, shields and people for.
    pub knights: u32,
    pub gold: u32,
    /// Carriers at work on the water.
    pub sailors: u32,
    /// All goods, carried first to carried last.
    pub transport: Vec<Good>,
    /// The same for leaving a store that is emptied.
    pub evacuation: Vec<Good>,
    /// Most and least knights in the houses, from 0 to 4, by how near an enemy is: far to near.
    pub garrisons: [[u8; 2]; 4],
    /// So many shall stay in the castle, and are there.
    pub castle_knights: u8,
    pub castle_now: u32,
}

/// Something kept in stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kept {
    Good(Good),
    Job(Job),
    Donkey,
}

/// Goods and people. Shields and water are counted once, under
/// [`Good::ShieldRomans`] and [`Good::Water`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Stock {
    pub items: Vec<(Kept, u32)>,
}

impl Stock {
    pub fn count(&self, of: Kept) -> u32 {
        self.items.iter().find(|i| i.0 == of).map_or(0, |i| i.1)
    }
}

/// Everything a player adjusts for the whole country.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Settings {
    pub distribution: Vec<Share>,
    /// Carried first to carried last.
    pub transport: Vec<Cargo>,
    /// 0-10 for each of [`TOOLS`].
    pub tools: [u8; 12],
    /// Tools ordered in addition.
    pub tool_orders: [u8; 12],
    /// For each of [`Military::ALL`], up to [`MILITARY_MOST`].
    pub military: [u8; 8],
}

/// How much of a good a kind of building gets, 0-10. The headquarters stands
/// for construction sites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Share {
    pub good: Good,
    pub to: Building,
    pub value: u8,
}

/// Largest value of each military setting.
pub const MILITARY_MOST: [u8; 8] = [10, 4, 4, 4, 10, 10, 10, 10];

pub const TOOLS: [Good; 12] = [
    Good::Tongs,
    Good::Hammer,
    Good::Axe,
    Good::Saw,
    Good::PickAxe,
    Good::Shovel,
    Good::Crucible,
    Good::RodAndLine,
    Good::Scythe,
    Good::Cleaver,
    Good::RollingPin,
    Good::Bow,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Military {
    Recruits,
    Defence,
    Defenders,
    Attackers,
    Interior,
    Center,
    Harbors,
    Border,
}

impl Military {
    pub const ALL: [Self; 8] = [
        Self::Recruits,
        Self::Defence,
        Self::Defenders,
        Self::Attackers,
        Self::Interior,
        Self::Center,
        Self::Harbors,
        Self::Border,
    ];
}

/// Goods that share a place in the order of transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cargo {
    Coins,
    Weapons,
    Beer,
    Iron,
    Gold,
    IronOre,
    Coal,
    /// Skins and armour, too: goods of an addon.
    Leather,
    Boards,
    Stones,
    Wood,
    Water,
    Food,
    Tools,
    Boats,
}

impl Cargo {
    /// In the usual order.
    pub const ALL: [Self; 15] = [
        Self::Coins,
        Self::Weapons,
        Self::Beer,
        Self::Iron,
        Self::Gold,
        Self::IronOre,
        Self::Coal,
        Self::Leather,
        Self::Boards,
        Self::Stones,
        Self::Wood,
        Self::Water,
        Self::Food,
        Self::Tools,
        Self::Boats,
    ];
}

/// A value the player moves with a slider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Setting {
    Share(Good, Building),
    /// Index into [`TOOLS`].
    Tool(u8),
    ToolOrder(u8),
    Military(Military),
    /// Soldiers of a rank that stay in the headquarters or harbour.
    Reserve(Point, u8),
    /// How many soldiers of a rank may be in a military building.
    Troops(Point, u8),
    EffectVolume,
    MusicVolume,
}

/// What can be done at a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Node {
    /// The largest building there is room for. [`Size::Harbor`]: a castle or
    /// harbour.
    pub site: Option<Size>,
    /// In the first game: the largest building that can take the place of the player's own here.
    pub instead: Option<Size>,
    /// Too close to a building that holds land for another military building.
    pub no_military: bool,
    /// A flag can be set.
    pub free_for_flag: bool,
    pub flag: Option<Flag>,
    /// A road without a flag here, or a flag's own road.
    pub road: bool,
    /// That road can become a donkey road.
    pub donkeys: bool,
    /// At the shore: waterways can begin here.
    pub water: bool,
    /// An enemy's military building.
    pub attack: Option<Attack>,
    /// With the cheats of the original: a headquarters can be put here.
    pub headquarters: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Flag {
    /// That of the headquarters, which cannot be pulled down.
    pub headquarters: bool,
    /// Where roads begin: west, northwest and so on clockwise.
    pub roads: [bool; 6],
}

/// Soldiers that can take part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Attack {
    pub soldiers: u16,
    /// Over the sea.
    pub by_sea: u16,
    /// In the first game: how many are near, far, very far and farthest away, and how many the window offers at first.
    pub groups: [u16; 4],
    pub offer: u16,
}

/// A building of this player, for its window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct House {
    pub at: Point,
    pub kind: Building,
    pub nation: Nation,
    pub inside: Inside,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inside {
    Site { boards: Material, stones: Material },
    /// A construction site of other goods than boards and stones.
    Materials(Vec<(Good, Material)>),
    Work(Work),
    Soldiers(Garrison),
    /// Storehouse, headquarters and harbour.
    Store(Store),
}

/// Building material of a construction site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Material {
    pub needed: u8,
    /// Lying there, not yet used.
    pub stored: u8,
    pub used: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Work {
    pub occupied: bool,
    /// In percent; nothing for the lookout tower and the catapult.
    pub productivity: Option<u8>,
    pub stopped: bool,
    pub needs: Vec<Need>,
    /// Shipyards build boats or ships.
    pub ships: Option<bool>,
    /// Temples can ask for one good.
    pub temple: Option<Wish>,
    /// Who works there and what is made, in buildings of which only the match knows it.
    pub worker: Option<Job>,
    pub makes: Option<Good>,
}

/// What a temple asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Wish {
    /// Whatever comes, gold too.
    #[default]
    Anything,
    IronOre,
    Coal,
    Stones,
}

impl Wish {
    pub const ALL: [Self; 4] = [Self::Anything, Self::IronOre, Self::Coal, Self::Stones];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Need {
    pub good: Good,
    pub stored: u8,
    pub room: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Garrison {
    pub soldiers: Vec<Soldier>,
    pub room: u8,
    pub coins: u8,
    pub coin_room: u8,
    /// Coins are delivered.
    pub gold: bool,
    pub armor: Option<Armor>,
    /// How many of each rank may be here. (With [`Troops::Ranks`].)
    pub limits: [u8; 5],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Soldier {
    /// 0-4.
    pub rank: u8,
    pub health: u8,
    pub full_health: u8,
    pub armor: bool,
}

/// What a military building has for its soldiers in matches with leather.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Armor {
    pub stored: u8,
    pub room: u8,
    /// It is delivered.
    pub wanted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Store {
    pub stock: Stock,
    pub orders: Vec<(Kept, StoreOrder)>,
    /// For the headquarters and harbours: soldiers kept back and the most
    /// that can be, for each rank.
    pub reserve: Option<[(u8, u8); 5]>,
    /// For harbours: whether an expedition is prepared.
    pub expedition: Option<bool>,
    /// The same for a voyage of discovery.
    pub exploration: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StoreOrder {
    pub take_out: bool,
    /// Nothing more is brought in.
    pub stop: bool,
    /// Everything is brought here from the other stores.
    pub collect: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreCommand {
    TakeOut,
    Stop,
    Collect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    pub name: String,
    pub color: Color,
    pub nation: Nation,
    /// 0-12, from the first of [`io::PORTRAITS`](wusel_formats_s2::content::io::PORTRAITS).
    pub portrait: u8,
    pub computer: bool,
    pub ally: bool,
    pub alive: bool,
    /// Milliseconds.
    pub ping: Option<u16>,
    pub alliance: Treaty,
    pub peace: Treaty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Treaty {
    #[default]
    None,
    /// Offered by this player.
    Offered,
    /// In force; seconds left, or without end.
    Valid(Option<u32>),
}

/// Number of values in a curve of the statistics.
pub const STEPS: usize = 31;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Statistic {
    Country,
    Buildings,
    Inhabitants,
    Merchandise,
    Military,
    Gold,
    Productivity,
    Vanquished,
}

impl Statistic {
    pub const ALL: [Self; 8] = [
        Self::Country,
        Self::Buildings,
        Self::Inhabitants,
        Self::Merchandise,
        Self::Military,
        Self::Gold,
        Self::Productivity,
        Self::Vanquished,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Period {
    Quarter,
    Hour,
    FourHours,
    SixteenHours,
}

impl Period {
    pub const ALL: [Self; 4] = [Self::Quarter, Self::Hour, Self::FourHours, Self::SixteenHours];

    pub fn minutes(self) -> u32 {
        [15, 60, 240, 960][self as usize]
    }
}

/// Kinds of goods in the merchandise statistics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Merchandise {
    Wood,
    Boards,
    Stones,
    Food,
    Water,
    Beer,
    Coal,
    IronOre,
    GoldOre,
    Iron,
    Coins,
    Tools,
    Weapons,
    Boats,
}

impl Merchandise {
    pub const ALL: [Self; 14] = [
        Self::Wood,
        Self::Boards,
        Self::Stones,
        Self::Food,
        Self::Water,
        Self::Beer,
        Self::Coal,
        Self::IronOre,
        Self::GoldOre,
        Self::Iron,
        Self::Coins,
        Self::Tools,
        Self::Weapons,
        Self::Boats,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum MessageKind {
    Military,
    Geologist,
    Economy,
    Other,
}

impl MessageKind {
    pub const ALL: [Self; 4] = [Self::Military, Self::Geologist, Self::Economy, Self::Other];
}

/// (Savegames have it with these names: do not change them.)
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Message {
    pub id: u32,
    pub kind: MessageKind,
    /// Played time when it came, in seconds.
    pub time: u32,
    pub news: News,
    pub at: Option<Point>,
}

/// The interface has the game's own words for all of these. (Savegames have
/// them with these names: do not change them.)
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum News {
    Occupied(Building),
    LookoutOccupied,
    Found(Option<Resource>),
    Attacked,
    Captured(Building),
    Lost(Building),
    LandLost(Building),
    Bombarded,
    StoreReady(Building),
    MineExhausted(Building),
    WellDry,
    NoFish,
    NoStone,
    NoRoomForShip,
    ShipReady,
    ExpeditionReady,
    ExpeditionLanded,
    Emergency(bool),
    NewBuilding(Building),
    /// Half hours since the game was saved, 1 or 2.
    NotSaved(u8),
    /// Player `from` offers a treaty: an alliance or peace.
    Offer { from: usize, alliance: bool },
    /// From another player or the map's script.
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ship {
    pub name: String,
    pub at: Point,
    pub cargo: Vec<(Kept, u32)>,
    pub target: Option<Point>,
    /// A ship on an expedition waits at a coast for orders.
    pub expedition: Option<Expedition>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Expedition {
    /// Where it can go on: north, north-east, south-east, south, south-west,
    /// north-west.
    pub ways: [bool; 6],
    pub can_land: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Layers {
    pub territory: bool,
    pub houses: bool,
    pub roads: bool,
    /// So many pixels wide and high, whatever the size of the map, with countries as chequered
    /// areas: the original's way. 0: two pixels for each node.
    pub square: u16,
}

#[derive(Debug, Clone)]
pub struct Outline {
    pub image: Arc<Image>,
    pub width: u16,
    pub height: u16,
    /// Node in the middle of the player's view and the size of the view in
    /// nodes, for the frame on the map.
    pub center: Point,
    pub view: (u16, u16),
    /// The map ends at its edges, and the left and right ones lean to the left: every row
    /// begins half a node farther left than the one above.
    pub leaning: bool,
    /// Below a map without edges it goes on so many nodes further to the east.
    pub shift: u16,
}

/// What a small map shows of a node besides its land.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sight {
    /// Index into [`Game::players`].
    pub owner: Option<u8>,
    pub house: bool,
    pub road: bool,
    /// The player's own building or its site.
    pub kind: Option<Building>,
    /// A flag of the player's with a road on which nobody works, or with more goods than it has room for.
    pub jam: bool,
}

/// What the first game's map shows alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sought {
    Kind(Building),
    /// Flags where something is wrong with the roads.
    Jams,
}

impl Outline {
    /// The node `dx` halves of a node and `dy` rows from the middle of the view, if the map has it.
    pub fn around(&self, dx: i32, dy: i32) -> Option<Point> {
        let (w, h) = (self.width.max(1) as i32, self.height.max(1) as i32);
        let y = self.center.y as i32 + dy;
        let x = 2 * self.center.x as i32 + (self.center.y as i32 & 1) + dx;
        if self.leaning {
            // Row by row the map begins half a node farther left.
            let from_edge = x + (y + 1) / 2 * 2 - (y & 1);
            if !(0..h).contains(&y) || !(0..2 * w).contains(&from_edge.rem_euclid(2 * w)) {
                return None;
            }
        }
        let row = y.rem_euclid(h);
        let x = (x + 2 * y.div_euclid(h) * self.shift as i32 - (row & 1)).div_euclid(2);
        Some(Point { x: x.rem_euclid(w) as u16, y: row as u16 })
    }

    /// Width of the picture in nodes.
    pub fn columns(&self) -> i32 {
        self.width.max(1) as i32 + if self.leaning { self.height as i32 / 2 } else { 0 }
    }

    /// By how many nodes a row begins to the left of the first one, and the first one to the
    /// right of the picture's edge.
    fn shift(&self, y: i32) -> (i32, i32) {
        if self.leaning { ((y + 1) / 2, self.height as i32 / 2) } else { (0, 0) }
    }

    /// Column and row of a node.
    pub fn place(&self, at: Point) -> (i32, i32) {
        let (x, y) = (at.x as i32, at.y as i32);
        let (left, margin) = self.shift(y);
        ((x + left).rem_euclid(self.width.max(1) as i32) - left + margin, y)
    }

    /// The node at a column and row, or the nearest one.
    pub fn node(&self, column: i32, row: i32) -> Point {
        let (w, h) = (self.width.max(1) as i32, self.height.max(1) as i32);
        if !self.leaning {
            return Point { x: column.rem_euclid(w) as u16, y: row.rem_euclid(h) as u16 };
        }
        let y = row.clamp(0, h - 1);
        let (left, margin) = self.shift(y);
        let x = (column - margin + left).clamp(0, w - 1) - left;
        Point { x: x.rem_euclid(w) as u16, y: y as u16 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Road {
    pub start: Point,
    /// All points including the start.
    pub points: Vec<Point>,
    pub route: Vec<Direction>,
    pub water: bool,
}

/// A question of the match, with a few answers to choose from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    /// No other question has it.
    pub id: u64,
    pub who: String,
    pub text: String,
    pub answers: Vec<String>,
    /// Seconds that are left for an answer.
    pub left: Option<u32>,
}

/// A lesson, with the words of the client: its tasks one after the other, and what the one of now is about.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lesson {
    /// Another one whenever there is something new to read.
    pub id: u64,
    pub title: String,
    pub tasks: Vec<String>,
    /// So many of them are done; all: the lesson is over.
    pub done: usize,
    /// Why and how.
    pub text: String,
    /// Where the task of now is done, and the name of the button that leads there.
    pub at: Option<Point>,
    pub show: String,
    /// Where one can go from here when it is over: [`Action::Lesson`].
    pub ways: Vec<String>,
}

impl Lesson {
    pub fn is_over(&self) -> bool {
        self.done >= self.tasks.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mission {
    pub text: String,
    /// What to do now.
    pub hint: Option<String>,
    /// Portrait of the speaker, entry of the interface archive.
    pub portrait: Option<u16>,
    /// All that has happened, to be read again; otherwise it happens now.
    pub diary: bool,
    /// The chapter is won: its gate can be entered ([`Action::EnterGate`]), or it goes on.
    pub gate: bool,
}

impl Mission {
    /// The text with the hint, which comes first in the diary.
    pub fn whole(&self) -> String {
        let (text, hint) = (self.text.trim_end(), self.hint.as_deref().unwrap_or(""));
        let (first, then) = if self.diary { (hint, text) } else { (text, hint) };
        let gap = if first.is_empty() || then.is_empty() { "" } else { "\n\n" };
        format!("{first}{gap}{then}")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Save {
    pub name: String,
    pub map: String,
    /// When it was saved, as the player should read it.
    pub date: String,
    /// Played time in seconds.
    pub time: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sound {
    pub effects: bool,
    /// 0-100.
    pub effect_volume: u8,
    pub music: bool,
    pub music_volume: u8,
}

/// What the player wants.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    // Commands for the simulation.
    SetFlag(Point),
    PullDownFlag(Point),
    DigUpRoad(Point),
    BuildRoad(Road),
    Build(Point, Building),
    /// A building or construction site.
    Demolish(Point),
    CallGeologist(Point),
    SendScout(Point),
    Attack { at: Point, soldiers: u16, strong: bool, by_sea: bool },
    Set(Setting, u8),
    SetTransport(Vec<Cargo>),
    Production { at: Point, stopped: bool },
    BuildShips { at: Point, ships: bool },
    GoldDelivery { at: Point, on: bool },
    ArmorDelivery { at: Point, on: bool },
    /// The strongest soldiers go home and others come for them.
    StrongestHome(Point),
    /// All soldiers but one of the lowest rank go home.
    SoldiersHome(Point),
    Temple { at: Point, wish: Wish },
    /// The cheat of the original: it stands there at once.
    Headquarters(Point),
    /// The road at this point becomes a donkey road.
    DonkeyRoad(Point),
    SetBuildOrder { custom: bool, order: Vec<Building> },
    Trade { to: Point, item: Kept, count: u32 },
    Store { at: Point, item: Kept, command: StoreCommand, on: bool },
    Expedition { at: Point, start: bool },
    Exploration { at: Point, start: bool },
    /// Index into [`Expedition::ways`].
    ShipWay { ship: usize, way: u8 },
    ShipLand { ship: usize },
    ShipCancel { ship: usize },
    /// `accept` with an open offer, otherwise an offer or its end.
    Treaty { player: usize, alliance: bool, accept: bool },
    /// In the first game: the castle comes here.
    PlaceCastle(Point),
    /// In the first game: so many people become knights now.
    CallKnights(u16),
    /// In the first game: a good comes to another place in the order of transport or (`stores`)
    /// of leaving a store.
    MoveGood { good: Good, to: u8, stores: bool },
    UsualOrder { stores: bool },
    /// In the first game: one step more or fewer knights in houses, by how near the enemy is.
    Garrison { threat: u8, least: bool, more: bool },
    /// In the first game: one more or fewer in the castle.
    KeepKnights { more: bool },
    RelieveKnights,
    /// What only the match knows.
    Other(Order),
    /// The same with what somebody has written in [`Line::write`].
    Named(Order, String),
    /// The same, but it only changes what its windows show.
    Note(Order),

    // Only this player's screen.
    /// Shows this point in the middle of the view.
    GoTo(Point),
    /// To where the view was before the last jump.
    GoBack,
    /// The road under construction was begun, changed or given up:
    /// [`crate::Ui::road`] has to be shown on the map.
    RoadChanged,
    DeleteMessage(u32),
    ToggleAid,
    ToggleNames,
    ToggleProductivity,
    ToggleZoom,
    /// The pictures of another game, or the original's again.
    SwitchLook,
    /// The settings of the program.
    Settings,
    /// The panel of the program for trying things in this match.
    TryThings,
    /// Write to its makers.
    Report,
    /// Everybody in the match compared, on a page over it.
    Standing,
    /// What is made of what, from this kind of building.
    Chains(Option<Building>),
    /// Everything one can look up.
    Help,
    TogglePause,
    ToggleSpeed,
    ToggleEffects,
    ToggleMusic,
    PlayTrack(usize),
    StopTrack,
    /// A click into an observation window, in pixels of the screen from its
    /// top left. The engine finds the point and calls
    /// [`crate::Ui::press_point`].
    PressWorld { window: u32, x: i32, y: i32 },
    /// The world in an observation window moves by so many pixels.
    MoveWorld { window: u32, dx: i32, dy: i32 },
    ZoomWorld { window: u32 },
    /// The main view goes to the place shown there.
    GoToWorld { window: u32 },
    /// It follows the nearest settler, or stops doing so.
    FollowInWorld { window: u32 },
    Save(String),
    Load(String),
    /// The client's page with all savegames; `load`: to load one, not to save the match.
    Saves { load: bool },
    Quit,
    /// The same, but the client asks first.
    AskToLeave,
    /// Leaves a chapter that is won.
    EnterGate,
    /// One of the answers to a question: see [`Asked`].
    Answer { question: u64, choice: u8 },
    /// One of the ways on from a lesson: index into [`Lesson::ways`].
    Lesson(usize),
    /// A sound of the interface.
    Play(Click),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Button,
    Fold,
    Pin,
    Pigeon,
}

impl Click {
    /// Entry of [`wusel_formats_s2::content::SOUND_ARCHIVE`].
    pub fn sound(self) -> usize {
        use wusel_formats_s2::content::sound;
        match self {
            Self::Button => sound::CLICK,
            Self::Fold => sound::FOLD_WINDOW,
            Self::Pin => sound::PIN_WINDOW,
            Self::Pigeon => sound::PIGEON,
        }
    }
}

impl Action {
    /// Whether it changes the game for all players.
    pub fn is_command(&self) -> bool {
        use Action::*;
        match self {
            Set(s, _) => !matches!(s, Setting::EffectVolume | Setting::MusicVolume),
            SetFlag(_)
            | PullDownFlag(_)
            | DigUpRoad(_)
            | BuildRoad(_)
            | Build(..)
            | Demolish(_)
            | CallGeologist(_)
            | SendScout(_)
            | Attack { .. }
            | SetTransport(_)
            | Production { .. }
            | BuildShips { .. }
            | GoldDelivery { .. }
            | ArmorDelivery { .. }
            | StrongestHome(_)
            | SoldiersHome(_)
            | Temple { .. }
            | DonkeyRoad(_)
            | SetBuildOrder { .. }
            | Trade { .. }
            | Store { .. }
            | Expedition { .. }
            | Exploration { .. }
            | ShipWay { .. }
            | ShipLand { .. }
            | ShipCancel { .. }
            | Treaty { .. }
            | PlaceCastle(_)
            | CallKnights(_)
            | MoveGood { .. }
            | UsualOrder { .. }
            | Garrison { .. }
            | KeepKnights { .. }
            | RelieveKnights
            | Other(_)
            | Named(..) => true,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_on_a_leaning_map() {
        let image = Arc::new(Image { width: 1, height: 1, origin_x: 0, origin_y: 0, rgba: vec![0; 4] });
        let mut o = Outline { image, width: 8, height: 6, center: Point::default(), view: (2, 2), leaning: true, shift: 0 };
        assert_eq!(o.columns(), 11);
        for y in 0..6 {
            for x in 0..8 {
                let (column, row) = o.place(Point { x, y });
                assert!((0..11).contains(&column), "{x},{y}: {column}");
                assert_eq!(o.node(column, row), Point { x, y });
            }
        }
        // Beside the map: the nearest place on it.
        assert_eq!(o.node(0, 0), Point { x: 0, y: 0 });
        assert_eq!(o.node(20, 9), Point { x: 4, y: 5 });
        o.leaning = false;
        (o.shift, o.center) = (3, Point { x: 2, y: 5 });
        assert_eq!(o.around(0, 0), Some(o.center));
        assert_eq!((o.around(1, 1), o.around(-1, -1)), (Some(Point { x: 6, y: 0 }), Some(Point { x: 2, y: 4 })));
        o.shift = 0;
        assert_eq!((o.columns(), o.place(Point { x: 7, y: 5 }), o.node(9, -1)), (8, (7, 5), Point { x: 1, y: 5 }));
    }
}
