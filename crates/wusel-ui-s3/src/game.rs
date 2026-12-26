//! What the interface asks the game, and what it wants done.
//!
//! The engine implements [`Game`] for one player on top of the simulation and
//! of its own client. The interface asks only for what is on the screen at the
//! moment, once per picture and event.

use crate::guest::Guest;
use crate::kinds::{Arm, House, Miracle};
use crate::look::Thing;
use std::sync::Arc;
pub use wusel_formats_s3::contents::{Good, People, Settler};
use wusel_formats_s3::picture::Picture;

/// A place on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Point {
    pub x: u16,
    pub y: u16,
}

/// Names a building, a ship or a settler; the interface only passes it on.
pub type Id = u64;

pub type Color = [u8; 3];

/// Where the player pointed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// In the player's view, in pixels of the screen from its top left. The
    /// engine knows what is seen there.
    View { x: i32, y: i32 },
    /// On the small map.
    Map(Point),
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

pub trait Game {
    // --- The player ---

    /// Of a [`Guest`]: the one it is most like.
    fn people(&self) -> People;
    fn guest(&self) -> Option<Guest> {
        None
    }
    /// The look that shows this thing of the player on the map, if it is not
    /// the usual one: the panel shows the same, see [`crate::look::Pic::Lent`].
    fn lent(&self, _thing: Thing) -> Option<u8> {
        None
    }
    /// Number of the player whose interface this is.
    fn me(&self) -> u8;
    /// Everybody in the match, also computers and those who have lost.
    fn players(&self) -> Vec<Player>;
    fn status(&self) -> Status;
    /// The goal of the match, if it has one of its own, and how far everybody is:
    /// a few short lines.
    fn goal(&self) -> Vec<String> {
        Vec::new()
    }

    /// What the match wants to know from the player.
    fn asked(&self) -> Option<Asked> {
        None
    }

    /// The time, the pictures a second and so on, for the small map: one line each, the widest
    /// first.
    fn numbers(&self) -> Vec<String> {
        Vec::new()
    }

    /// Everything that the bar over the land can count, settlers first, on all of the player's
    /// land; `None`: there is no bar.
    fn counters(&self) -> Option<Vec<Counter>> {
        None
    }

    /// Numbers that are ready to be taken for the bar, and the words for "keep those of now", if
    /// they can be kept.
    fn counter_sets(&self) -> (Vec<CounterSet>, Option<String>) {
        (Vec::new(), None)
    }

    // --- The map ---

    /// Width and height in points.
    fn map_size(&self) -> (u16, u16);
    /// The small map as a picture of `width` x `height` pixels: the whole land
    /// as a slanted parallelogram, transparent beside it. Called for every
    /// picture: keep it, and draw it anew once in a while.
    fn minimap(&self, show: MapShow, width: u32, height: u32) -> Option<Minimap>;

    // --- The economy around the middle of the view ---

    /// Whether the building is offered at all (missions leave some out).
    fn can_build(&self, house: House) -> bool;
    /// Finished buildings of a kind, and building sites.
    fn count(&self, house: House) -> (u32, u32);
    fn stock(&self, good: Good) -> u32;
    /// Whether stores take the good.
    fn is_stored(&self, good: Good) -> bool;
    /// Which buildings get the good, and how much of it (0 to 100 each). Empty
    /// if there is nothing to set.
    fn shares(&self, good: Good) -> Vec<(House, u8)>;
    /// All goods, the most urgent first.
    fn transport(&self) -> Vec<Good>;
    /// How many of a tool or weapon are ordered (0 to 99), and how often it is
    /// made otherwise (0 to 100).
    fn production(&self, good: Good) -> (u8, u8);
    /// How much of the good shall lie in stock (0: whatever comes), here or
    /// around a building; `None` in a match without target stocks.
    fn target(&self, _building: Option<Id>, _good: Good) -> Option<u16> {
        None
    }
    /// Made in each of the last sixty minutes, the present last.
    fn produced(&self, good: Good) -> Vec<u32>;

    // --- Settlers ---

    fn settlers(&self, kind: Settler) -> u32;
    fn beds(&self) -> Beds;
    fn professions(&self) -> Professions;
    fn army(&self) -> Army;
    /// How far the manna goes for a miracle, in percent.
    fn manna(&self, miracle: Miracle) -> u8;

    // --- What is selected ---

    fn selection(&self) -> Selection;
    /// Changes whenever the player selects something else, but not when what
    /// is selected changes.
    fn selection_number(&self) -> u32;

    // --- Messages ---

    /// Oldest first.
    fn messages(&self) -> Vec<Message>;
    /// What was written lately and is still to be seen, oldest first.
    fn chat(&self) -> Vec<ChatLine>;

    // --- Files and settings ---

    fn saves(&self) -> Vec<Save>;
    fn settings(&self) -> Settings;
    /// When the match is over for the player.
    fn end(&self) -> Option<End>;
    /// How the match stands, while somebody reads that page.
    fn standing(&self) -> Option<Arc<Standing>> {
        None
    }
}

/// Something the bar over the land counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Counted {
    /// Those without work.
    Carriers,
    Diggers,
    Builders,
    /// Of all other trades: they have no building.
    Workers,
    /// All soldiers, and how well they fight on foreign land, in percent.
    Soldiers,
    Strength,
    Good(Good),
}

impl Counted {
    /// Everything there is.
    pub fn all() -> impl Iterator<Item = Self> {
        let people = [Self::Carriers, Self::Diggers, Self::Builders, Self::Workers, Self::Soldiers, Self::Strength];
        people.into_iter().chain(crate::kinds::GOODS.map(Self::Good))
    }

    pub fn is_person(self) -> bool {
        !matches!(self, Self::Good(_))
    }

    /// For a file: never change these.
    pub fn id(self) -> String {
        match self {
            Self::Carriers => "carriers".into(),
            Self::Diggers => "diggers".into(),
            Self::Builders => "builders".into(),
            Self::Workers => "workers".into(),
            Self::Soldiers => "soldiers".into(),
            Self::Strength => "strength".into(),
            Self::Good(good) => format!("{good:?}").to_lowercase(),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::all().find(|c| c.id() == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counter {
    pub what: Counted,
    pub n: u32,
    /// The player has chosen it: its place in the bar.
    pub shown: Option<usize>,
}

/// Numbers for the bar that are ready to be taken: what they are called, and what they count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CounterSet {
    pub name: String,
    pub all: Vec<Counted>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    pub number: u8,
    pub name: String,
    pub people: People,
    pub color: Color,
    pub team: u8,
    pub human: bool,
    /// Has lost or left.
    pub gone: bool,
    /// Gets what the player writes with "individual setup".
    pub hears: bool,
    pub ally: bool,
    /// Has offered an alliance.
    pub offers: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Status {
    pub paused: bool,
    /// Nobody else plays: minutes can be skipped.
    pub alone: bool,
    /// Whoever plays here may try things ([`Action::TryThings`]).
    pub tries: bool,
    pub can_save: bool,
    /// Seconds played.
    pub time: u32,
    /// Seconds until the match ends, if it has a limit.
    pub left: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Land {
    /// Mountains, swamps and so on, with the borders.
    #[default]
    Landscape,
    /// In the players' colours.
    Players,
    /// Only land and sea, with the borders.
    Simple,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Dots {
    #[default]
    Soldiers,
    All,
    None,
}

/// What the buttons beside the small map choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MapShow {
    pub land: Land,
    pub settlers: Dots,
    pub buildings: bool,
}

impl Default for MapShow {
    fn default() -> Self {
        Self { land: Land::default(), settlers: Dots::default(), buildings: true }
    }
}

#[derive(Debug, Clone)]
pub struct Minimap {
    pub image: Arc<Picture>,
    /// The part of the picture that is seen in the view: left, top, right and
    /// bottom, from 0 to 1.
    pub view: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Beds {
    pub beds: u32,
    /// Settlers who are not soldiers, and soldiers.
    pub civilians: u32,
    pub soldiers: u32,
}

/// Percent of the working people, or a number of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Professions {
    /// At least so many carriers.
    pub carriers: u8,
    /// At most so many.
    pub diggers: u8,
    pub builders: u8,
}

/// In the order of [`Arm::ALL`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Army {
    /// Fighting strength in foreign land in percent.
    pub offensive: u8,
    /// Level of new soldiers: 0 to 2.
    pub levels: [u8; 3],
    /// Whether there is enough manna to promote them.
    pub can_promote: [bool; 3],
    /// Promotion under way and how far it is; otherwise how far the manna goes
    /// for the next one. In percent.
    pub promoting: Option<Arm>,
    pub promotion: u8,
    /// Weapons in the barracks.
    pub weapons: [u16; 3],
    /// Soldiers ordered.
    pub ordered: [u8; 3],
    /// Every weapon gets a soldier at once.
    pub automatic: bool,
    /// Settlers who could become soldiers.
    pub free: u32,
    /// Those there are, by arm and level.
    pub troops: [[Troop; 3]; 3],
}

/// The soldiers of an arm and a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Troop {
    pub count: u32,
    /// What one of them takes with a hit in foreign land, and what he can bear.
    pub hit: u16,
    pub health: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Selection {
    #[default]
    Nothing,
    House(Box<HouseInfo>),
    Settlers(Vec<Picked>),
    /// Catapults, ballistas, cannons or gongs.
    /// The shots they have together; `None`: they need no ammunition.
    Machines { count: u32, ammo: Option<u32> },
    Ship(Box<ShipInfo>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picked {
    pub kind: Settler,
    pub count: u32,
    pub wounded: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Work {
    Stopped,
    #[default]
    Normal,
    /// Goods are brought here first.
    Urgent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HouseInfo {
    pub id: Id,
    pub house: House,
    /// Whose pictures show it.
    pub people: People,
    /// Who has built it, if not they.
    pub guest: Option<Guest>,
    pub work: Work,
    /// Whether it can be stopped: workshops and building sites.
    pub can_stop: bool,
    /// Whether it has a work area that can be moved.
    pub has_area: bool,
    /// Goods lying here or, at a building site, still needed.
    pub goods: Vec<(Good, u32)>,
    /// The only good that is made here, if it can have a target stock, and how
    /// much of it is in stock.
    pub makes: Option<(Good, u32)>,
    /// Why nobody works in a finished building; nothing while they do.
    pub why: Option<Why>,
    /// How the last pieces of work of those went who need some luck: so many
    /// brought something, so many nothing.
    pub runs: Option<[u8; 2]>,
    pub inside: Inside,
}

/// Why a workshop stands still.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    Stopped,
    NoWorker,
    /// Nobody can learn the work.
    NoCarrier,
    NoTool(Good),
    /// All of these are needed.
    NoGoods(Vec<Good>),
    /// The miner has nothing to eat.
    Hungry,
    NoRoom,
    /// The target stock is reached.
    Enough,
    /// The work area has nothing to do.
    NothingFound,
    /// Nothing is left under a mine.
    Empty,
    NoOrders,
    Growing,
    NoPatients,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Inside {
    #[default]
    Plain,
    /// A building site; while the ground is made even, how far that is in
    /// percent.
    Site { levelled: Option<u8> },
    /// Chance of a mine to find something in percent.
    Mine { findings: u8 },
    Soldiers(Garrison),
    /// A store's own settings: the goods it takes.
    Store { takes: Vec<Good> },
    /// A marketplace or landing dock.
    Trade(Trade),
    Shipyard(Shipyard),
    /// Whether a machine and ammunition are ordered; `None`: the machine needs none.
    Machines { machine: bool, ammo: Option<bool> },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Garrison {
    /// On the roof, and below.
    pub bowmen: Vec<Place>,
    pub infantry: Vec<Place>,
    /// Inside or called, in the order of [`Arm::ALL`].
    pub count: [u8; 3],
    /// Outside, free and near enough to be called.
    pub near: [u16; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Empty,
    /// Somebody is on the way.
    Called,
    Taken(Settler),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Trade {
    pub by_sea: bool,
    /// Goods to be sent; [`UNLIMITED`] for ever.
    pub goods: Vec<(Good, u16)>,
    /// Three places on the way and the end.
    pub places: [bool; 4],
    /// A landing dock without a dock cannot do anything.
    pub has_dock: bool,
}

pub const UNLIMITED: u16 = u16::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shipyard {
    pub has_dock: bool,
    pub making: Option<Product>,
}

/// What a shipyard or a hall makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Product {
    /// For settlers.
    TransportShip,
    TradeShip,
    Machine,
    Ammunition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShipInfo {
    pub id: Id,
    pub trade: bool,
    pub people: Vec<(Settler, u32)>,
    pub goods: Vec<(Good, u32)>,
    /// Lies at a coast where it can be unloaded.
    pub can_unload: bool,
}

/// What the four buttons at the bottom of the panel stand for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Topic {
    Battle,
    General,
    Resources,
    Trade,
}

impl Topic {
    /// As in the newest version of the game; older ones begin with the second.
    pub const ALL: [Self; 4] = [Self::Battle, Self::General, Self::Resources, Self::Trade];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Words {
    /// A text of the game's file 08, and what to put into it.
    Game(u16, Vec<String>),
    Plain(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub id: u32,
    pub topic: Topic,
    pub text: Words,
    pub at: Option<Point>,
    pub read: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatLine {
    /// The sender; `None`: from the game.
    pub from: Option<u8>,
    pub text: Words,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Hearers {
    #[default]
    All,
    Allies,
    /// The players marked in the list.
    Marked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Save {
    pub name: String,
    pub map: String,
    /// Date and time as the player reads them.
    pub date: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Settings {
    /// 0 to 100.
    pub effects: u8,
    pub music: u8,
    /// 0 to 9: 9 only shows the most important messages.
    pub messages: u8,
    /// 0 to 100.
    pub scroll_speed: u8,
    /// Scrolls when the pointer is at the edge of the screen.
    pub edge_scroll: bool,
    pub hears: Hearers,
}

/// The table shown when the match is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct End {
    pub outcome: Outcome,
    pub rows: Vec<Score>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Won,
    Lost,
    Draw,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Score {
    pub name: String,
    pub color: Color,
    /// Score, settlers, buildings, food, mines, gold, manna, soldiers,
    /// battles.
    pub values: [u32; 9],
}

/// How the match stands: numbers of those whom the player may know them of. The original has
/// such a table only at the end of a match.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Standing {
    pub tables: Vec<Sums>,
    pub courses: Vec<Course>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sums {
    pub name: String,
    pub columns: Vec<String>,
    /// Colour and name of a player, and a number for each column.
    pub rows: Vec<(Color, String, Vec<String>)>,
}

/// One of the numbers in the course of the match.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Course {
    pub name: String,
    /// Everybody's part of the whole counts, not the number.
    pub shares: bool,
    pub lines: Vec<Line>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Line {
    pub color: Color,
    pub name: String,
    /// Second of the match and number, in the order of time.
    pub points: Vec<(u32, u32)>,
}

/// A number the player sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Setting {
    /// 0 to 100.
    Share(Good, House),
    Production(Good),
    /// 0 to 99.
    Ordered(Good),
    Recruit(Arm),
    /// Percent.
    Carriers,
    Diggers,
    Builders,
    /// How much shall lie in stock, here or around a building; 0: whatever
    /// comes.
    Target(Option<Id>, Good),
    /// Goods a marketplace or landing dock sends; [`UNLIMITED`] for ever.
    Trade(Id, Good),
    /// Soldiers of a kind in a building.
    Garrison(Id, Arm),
    Effects,
    Music,
    Messages,
    ScrollSpeed,
}

impl Setting {
    /// Largest value apart from [`UNLIMITED`].
    pub fn max(self) -> u16 {
        match self {
            Self::Ordered(_) | Self::Recruit(_) | Self::Garrison(..) => 99,
            Self::Trade(..) => 999,
            Self::Target(..) => 200,
            Self::Messages => 9,
            _ => 100,
        }
    }
}

/// What the selected ones do at a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Go {
    /// Soldiers fight whom they meet.
    Normal,
    /// Do not let anybody stop them.
    Straight,
    /// After what they were told before.
    Then,
    /// There and back again; pioneers, geologists and thieves begin to work.
    Patrol,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pick {
    Only,
    Add,
    /// All of the same kind near what is there.
    SameKind,
    /// All settlers near what is there.
    AllNear,
}

/// Which specialists to select.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reach {
    All,
    Visible,
    One,
}

/// Work for selected specialists, soldiers and machines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Task {
    TakeLand,
    FindResources,
    StealGoods,
    HoldPosition,
    CollectAmmunition,
}

/// Sounds of the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Click {
    Button,
    Message,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    // --- Commands for the simulation ---
    Build { house: House, at: Spot },
    Crush(Id),
    SetWork { building: Id, work: Work },
    SetWorkArea { building: Id, at: Spot },
    /// As many soldiers as fit, or one.
    FillGarrison { building: Id, full: bool },
    /// Whether stores take a good; `store`: only this one, with settings of
    /// its own from now on.
    SetStored { store: Option<Id>, good: Good, on: bool },
    /// All stores take what this one takes.
    ShareStoreSettings(Id),
    SetTransport(Vec<Good>),
    /// Carriers near the middle of the view become specialists, or pioneers
    /// carriers.
    Convert { from: Settler, to: Settler, count: u16 },
    Promote(Arm),
    CancelPromotion,
    RecruitAutomatically(bool),
    Miracle { miracle: Miracle, at: Spot },
    /// `on`: begin with it, otherwise stop it.
    Make { building: Id, product: Product, on: bool },
    PlaceDock { building: Id, at: Spot },
    /// `number`: 0 to 2 on the way, 3 the end of the route.
    SetTradePlace { building: Id, number: u8, at: Spot },
    Go { at: Spot, how: Go },
    Do(Task),
    Unload(Id),
    SetAlly { player: u8, on: bool },
    /// Numbers of the economy are commands, volumes and the like are not: see
    /// [`Action::is_command`].
    Set(Setting, u16),

    // --- For this player's own screen ---
    /// From corner to corner of a rectangle in the view; a click has both at
    /// the same place.
    Select { from: Spot, to: Spot, how: Pick },
    SelectKind { kind: Settler, reach: Reach },
    /// Nothing is selected any more.
    Deselect,
    SelectWounded,
    SetGroup(u8),
    /// `center`: also go there.
    SelectGroup { number: u8, center: bool },
    /// The next building of the same kind.
    NextBuilding(Id),
    /// The view moves by this many pixels of the screen.
    Scroll { dx: i32, dy: i32 },
    GoTo(Spot),
    /// Back to where the view was before the last message was shown.
    GoBack,
    /// To the next one of what a number of the bar over the land counts.
    Find(Counted),
    Say { text: String, to: Hearers },
    SetHearers(Hearers),
    SetHears { player: u8, on: bool },
    ReadMessage(u32),
    SetEdgeScroll(bool),
    /// One of the answers to a question: see [`Asked`].
    Answer { question: u64, choice: u8 },
    /// The bar over the land counts this, or does not any more.
    Count { what: Counted, shown: bool },
    /// It counts these in this order.
    CountAll(Vec<Counted>),
    /// What it counts is to be kept, see [`Game::counter_sets`].
    KeepCounters,
    /// `None`: the engine finds a name.
    Save(Option<String>),
    Load(String),
    /// The client's page with all savegames; `load`: to load one, not to save the match.
    Saves { load: bool },
    Quit,
    /// The same, but the client asks first.
    AskToLeave,
    /// After the match: watch on.
    KeepWatching,
    TogglePause,
    /// The pictures of another game, or the original's again.
    SwitchLook,
    /// The settings of the program.
    AllSettings,
    /// The panel of the program for trying things in this match.
    TryThings,
    /// Write to its makers.
    Report,
    /// Everybody in the match compared, on a page over it.
    Standing,
    /// What is made of what, from this building.
    Chains(Option<Id>),
    /// Everything one can look up.
    Help,
    SkipMinute,
    Play(Click),
}

impl Action {
    /// Whether it changes the game and has to go to all players' machines.
    pub fn is_command(&self) -> bool {
        use Action::*;
        match self {
            Set(s, _) => !matches!(s, Setting::Effects | Setting::Music | Setting::Messages | Setting::ScrollSpeed),
            Build { .. } | Crush(_) | SetWork { .. } | SetWorkArea { .. } | FillGarrison { .. } => true,
            SetStored { .. } | ShareStoreSettings(_) | SetTransport(_) | Convert { .. } => true,
            Promote(_) | CancelPromotion | RecruitAutomatically(_) | Miracle { .. } | Make { .. } => true,
            PlaceDock { .. } | SetTradePlace { .. } | Go { .. } | Do(_) | Unload(_) | SetAlly { .. } => true,
            SkipMinute => true,
            _ => false,
        }
    }
}
