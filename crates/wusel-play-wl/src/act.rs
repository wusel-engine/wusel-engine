// SPDX-License-Identifier: GPL-3.0-or-later

//! What the parts of windows do when they are pressed.

use wusel_formats_wl::model::{BuildingId, Item, WareId};
use wusel_s2::geometry::Pt;
use wusel_wl::{Id, Order};

/// What a window is about.
#[derive(Clone, Debug, PartialEq)]
pub enum Topic {
    /// A place on the land.
    Place(Pt),
    /// The same while a road is being built.
    /// `from`: where it begins.
    RoadPlace { flag: Option<Pt>, from: Pt, water: bool },
    Building(Id),
    /// Of a flag's two economies.
    Economy(Id),
    Attack(Id),
    Ship(Id),
    Ships,
    /// More for the expedition of a port.
    Luggage(Id),
    Sure(Sure),
    MainMenu,
    /// Ours, where the original has a button for its encyclopedia.
    HelpMenu,
    MapMenu,
    ShowMenu,
    SpeedMenu,
    StatisticsMenu,
    SmallMap,
    Messages,
    Objectives,
    Players,
    Stock,
    WareStatistics,
    BuildingStatistics,
    SoldierStatistics,
    Statistics,
    Encyclopedia,
    World(u32),
    /// A part of a scenario's story, by its number.
    Story(u32),
    /// A trade shall go on longer.
    Extend(u32),
    /// What the script of the match wants to know: see [`crate::asked`].
    Asked,
}

impl Topic {
    /// Lists that hang on a button of the toolbar.
    pub fn is_menu(&self) -> bool {
        matches!(self, Topic::MainMenu | Topic::HelpMenu | Topic::MapMenu | Topic::ShowMenu | Topic::SpeedMenu | Topic::StatisticsMenu)
    }

    /// Belongs to a place that was just pressed.
    pub fn is_place(&self) -> bool {
        matches!(self, Topic::Place(_) | Topic::RoadPlace { .. })
    }

    /// The same kind of window, for what is remembered of it.
    pub fn is_like(&self, other: &Topic) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

/// A trade that somebody is about to offer.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    /// 0: nobody yet.
    pub to: u8,
    /// In each batch.
    pub gives: Vec<(WareId, u32)>,
    pub wants: Vec<(WareId, u32)>,
    pub count: u32,
    pub endless: bool,
}

impl Default for Draft {
    fn default() -> Draft {
        Draft { to: 0, gives: Vec::new(), wants: Vec::new(), count: 1, endless: false }
    }
}

impl Draft {
    pub fn batches(&self) -> Option<u32> {
        (!self.endless).then_some(self.count)
    }
}

/// Before something is lost.
#[derive(Clone, Debug, PartialEq)]
pub enum Sure {
    Destroy(Id),
    Dismantle(Id),
    Enhance(Id, BuildingId),
    Sink(Id),
    EndExpedition(Id),
    CancelTrade(u32),
    Resign,
    Leave,
    /// The question, what it is about, and the keys for the answer, in the client's words.
    Load([String; 3]),
}

/// What an entry of the encyclopedia is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Building(BuildingId),
    Item(Item),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    Places,
    Names,
    Status,
    Soldiers,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Order(Order),
    Orders(Vec<Order>),
    /// Opens a window, or closes it.
    Open(Topic),
    /// Closes this window as well.
    Then(Box<Act>),
    Both(Box<Act>, Box<Act>),
    /// What somebody puts together.
    Draft(Box<Draft>),
    Close,
    Tab(usize),
    /// Chosen or not, by number; what that is depends on the window.
    Mark(u32),
    MarkAll(Vec<u32>),
    /// Only this one.
    Only(u32),
    Value(i32),
    Subject(Subject),
    /// Back to the list of them.
    NoSubject,
    GoTo(Pt),
    /// The same, and which one of a list it was.
    Step(i32, Pt),
    /// Another view's place in the middle of the large one.
    Center(u32),
    /// Begins a road at a flag.
    Road(Pt),
    Waterway(Pt),
    /// Ends it here, with a flag.
    EndRoad(Pt),
    CancelRoad,
    /// Write a new name for a ship or a warehouse.
    Write(Id),
    /// Somebody has read a part of the story.
    Told { tale: u32, leave: bool },
    /// One of the answers to [`Topic::Asked`].
    Answer { question: u64, choice: u8 },
    /// Builds, and goes on with the road to it.
    Build(Pt, BuildingId),
    Flag(Pt),
    Watch(Pt),
    /// Another view follows somebody.
    Follow(u32),
    /// The land where this building works.
    Area(Id),
    ZoomBy(f32),
    ZoomReset,
    Toggle(Switch),
    /// A layer of the small map.
    Layer(u8),
    Read(u32),
    Archive(Vec<u32>),
    Pause,
    Faster,
    Slower,
    Save,
    Load,
    LoadNow,
    /// The client's page with all savegames; `load`: to load one, not to save the match.
    Saves { load: bool },
    /// The client asks whether to leave the match.
    AskToLeave,
    Settings,
    /// What is made of what, from this kind of building.
    Chains(Option<BuildingId>),
    /// Compare everybody in the match.
    Standing,
    TryThings,
    /// Everything one can look up.
    Help,
    /// Write to the makers of the program.
    Report,
    SwitchLook,
    Leave,
}
