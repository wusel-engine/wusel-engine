// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything the data files say, as plain data. Objects refer to each other
//! by ids, which are positions in the lists of [`Data`].
//!
//! The lists are sorted by name, so the ids depend only on the set of loaded
//! objects. Another version of the data or another add-on shifts them: a
//! savegame must keep names, not ids.

use serde::{Deserialize, Serialize};

use crate::program::{AnimationId, CritterAction, ImmovableAction, Program, SiteAction, WorkerAction};
use crate::start::StartingCondition;

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident,)*) => {$(
        $(#[$doc])*
        #[derive(
            Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        pub struct $name(pub u16);

        impl $name {
            pub fn index(self) -> usize {
                usize::from(self.0)
            }
        }
    )*};
}

ids! {
    WareId,
    WorkerId,
    BuildingId,
    ImmovableId,
    ShipId,
    CritterId,
    TerrainId,
    ResourceId,
    /// A word like `tree` or `rocks` by which workers find objects.
    AttributeId,
}

/// A ware or a worker: buildings can take in both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Item {
    Ware(WareId),
    Worker(WorkerId),
}

pub type Wares = Vec<(WareId, u32)>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Data {
    pub wares: Vec<Ware>,
    pub workers: Vec<Worker>,
    pub buildings: Vec<Building>,
    pub immovables: Vec<Immovable>,
    pub ships: Vec<Ship>,
    pub critters: Vec<Critter>,
    pub terrains: Vec<Terrain>,
    pub resources: Vec<Resource>,
    /// Names of the attributes.
    pub attributes: Vec<String>,
    pub tribes: Vec<Tribe>,
    pub editor: Editor,
    /// Fields that the reader does not know, and other oddities that do not
    /// keep the data from being used. Empty for the original data.
    pub warnings: Vec<String>,
    /// A number over all rule files that were read. Two players whose numbers
    /// differ do not have the same data.
    pub fingerprint: u64,
}

/// What all things on the map have in common.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub name: String,
    /// The name for players.
    pub descname: String,
    /// Sorted.
    pub attributes: Vec<AttributeId>,
    /// Sorted by name; one with directions is six entries, `walk_ne` ….
    pub animations: Vec<Animation>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Animation {
    pub name: String,
    /// Folder and beginning of the file names, see [`crate::sheet`].
    pub file: String,
    /// The pixel of a frame that lies on the object's position on the map,
    /// for the pictures of scale 1.
    pub hotspot: (i32, i32),
    /// Milliseconds.
    pub frame_time: u32,
    pub frames: Frames,
    /// The one for menus.
    pub representative_frame: u32,
    /// Stop at the last frame.
    pub play_once: bool,
    /// Played with every first frame.
    pub sound: Option<Sound>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Frames {
    /// One file per frame; their number is known only from the files.
    Files,
    /// All frames in one picture, row by row.
    Sheet {
        frames: u32,
        columns: u32,
        rows: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sound {
    /// Without number and extension: one of `<path>_00.ogg`, `<path>_01.ogg`
    /// …, or `<path>.ogg`.
    pub path: String,
    /// Chance to be played, 0 to [`crate::program::FULL`]. Sounds with
    /// `allow_multiple` may play several times at once.
    pub priority: u16,
    pub allow_multiple: bool,
}

/// Help texts by topic: `purpose`, `note`, `performance`, `lore` ….
pub type HelpTexts = Vec<(String, String)>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ware {
    pub object: Object,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkerKind {
    Worker,
    Carrier,
    Ferry,
    Soldier,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Worker {
    pub object: Object,
    pub kind: WorkerKind,
    pub vision_range: u32,
    /// Where a carried ware is drawn.
    pub ware_hotspot: (i32, i32),
    /// `None`: a warehouse cannot make this worker.
    pub buildcost: Option<Vec<(Item, u32)>>,
    /// The next rank and the experience it takes.
    pub becomes: Option<(WorkerId, u32)>,
    pub programs: Vec<Program<WorkerAction>>,
    /// In the order of [`crate::program::Direction::ALL`].
    pub walk: [AnimationId; 6],
    pub walk_loaded: [AnimationId; 6],
    pub soldier: Option<Box<Soldier>>,
}

/// One skill of a soldier. The value at a level is `base + level * increase`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillLevels {
    pub max_level: u32,
    pub base: u32,
    /// An attack is random between `base` and this.
    pub maximum: u32,
    pub increase: u32,
    /// One for each level.
    pub pictures: Vec<String>,
}

/// Soldiers whose levels lie in these ranges (first and last).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Levels {
    pub health: (u32, u32),
    pub attack: (u32, u32),
    pub defense: (u32, u32),
    pub evade: (u32, u32),
}

/// A choice of animations by level.
pub type ByLevel = Vec<(AnimationId, Levels)>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Soldier {
    /// Hit points.
    pub health: SkillLevels,
    /// Hit points taken by a blow, in hundredths.
    pub attack: SkillLevels,
    /// Percent by which a blow is weakened.
    pub defense: SkillLevels,
    /// Percent of blows that miss.
    pub evade: SkillLevels,
    /// Facing west and east.
    pub attack_success: [ByLevel; 2],
    pub attack_failure: [ByLevel; 2],
    pub evade_success: [ByLevel; 2],
    pub evade_failure: [ByLevel; 2],
    pub die: [ByLevel; 2],
    pub idle: ByLevel,
    pub walk: Vec<([AnimationId; 6], Levels)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildingSize {
    Small,
    Medium,
    Big,
    Mine,
    Port,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Building {
    pub object: Object,
    /// `None` for construction and dismantle sites.
    pub size: Option<BuildingSize>,
    /// `None`: only by enhancing another building, or not at all.
    pub buildcost: Option<Wares>,
    /// `None`: cannot be dismantled.
    pub return_on_dismantle: Option<Wares>,
    pub enhancement: Option<Enhancement>,
    /// The building that is enhanced to this one.
    pub enhanced_from: Option<BuildingId>,
    pub destructible: bool,
    /// Can only stand on an immovable with this attribute.
    pub built_over: Option<AttributeId>,
    /// Only offered on maps with port spaces …
    pub needs_seafaring: bool,
    /// … or with waterways.
    pub needs_waterways: bool,
    /// `None`: 4 more than it conquers.
    pub vision_range: Option<u32>,
    pub ai: AiHints,
    pub kind: BuildingKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Enhancement {
    pub building: BuildingId,
    pub cost: Wares,
    /// Returned in addition when the enhanced building is dismantled.
    pub return_on_dismantle: Wares,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BuildingKind {
    ProductionSite(ProductionSite),
    /// Trains soldiers with programs like those of a production site.
    TrainingSite(ProductionSite, TrainingSite),
    MilitarySite(MilitarySite),
    /// Also headquarters and ports (size `Port`).
    Warehouse(Warehouse),
    Market {
        local_carrier: WorkerId,
        trade_carrier: WorkerId,
    },
    ConstructionSite,
    DismantleSite,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProductionSite {
    /// What it stores, and how much of each.
    pub inputs: Vec<(Item, u32)>,
    /// Sorted by name; the first one is the main worker.
    pub working_positions: Vec<(WorkerId, u32)>,
    pub programs: Vec<SiteProgram>,
    /// Shown when the site finds nothing any more.
    pub out_of_resource: Option<OutOfResource>,
    pub resource_not_needed: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SiteProgram {
    /// What the player reads while it runs.
    pub descname: String,
    pub program: Program<SiteAction>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutOfResource {
    pub title: String,
    pub heading: String,
    pub message: String,
    /// Only below this productivity in percent.
    pub productivity_threshold: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrainingSite {
    pub soldier_capacity: u32,
    /// How many rounds without progress before a soldier is sent away.
    pub trainer_patience: u32,
    pub no_soldier: String,
    pub no_soldier_for_level: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MilitarySite {
    pub max_soldiers: u32,
    pub heal_per_second: u32,
    /// Radius of the land it takes.
    pub conquers: u32,
    pub prefer_heroes: bool,
    pub messages: MilitaryMessages,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MilitaryMessages {
    pub occupied: String,
    pub aggressor: String,
    pub attack: String,
    pub defeated_enemy: String,
    pub defeated_you: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Warehouse {
    pub heal_per_second: u32,
    pub conquers: u32,
    pub max_garrison: u32,
}

/// Advice for computer players. Times are seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiHints {
    pub needs_water: bool,
    pub space_consumer: bool,
    pub expansion: bool,
    pub fighting: bool,
    pub mountain_conqueror: bool,
    pub shipyard: bool,
    pub supports_seafaring: bool,
    pub requires_supporters: bool,
    pub prohibited_till: u32,
    pub forced_after: u32,
    pub basic_amount: u32,
    /// The most buildings of this kind for very weak, weak and normal players.
    pub limits: [Option<u32>; 3],
    pub trainingsites_max_percent: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImmovableSize {
    None,
    Small,
    Medium,
    Big,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Immovable {
    pub object: Object,
    pub size: ImmovableSize,
    /// For ships and ferries that are built on the shore.
    pub buildcost: Option<Wares>,
    pub terrain_affinity: Option<TerrainAffinity>,
    /// The kind of tree, for all its ages.
    pub species: Option<String>,
    /// `main` always exists.
    pub programs: Vec<Program<ImmovableAction>>,
}

/// Which soil a tree likes, see [`crate::growth`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TerrainAffinity {
    /// 0 to 1000.
    pub fertility: u32,
    /// 0 to 1000.
    pub humidity: u32,
    /// Kelvin.
    pub temperature: u32,
    /// 0 to 99: how much a bad soil matters.
    pub pickiness: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ship {
    pub object: Object,
    pub vision_range: u32,
    pub capacity: u32,
    pub hitpoints: u32,
    pub min_attack: u32,
    pub max_attack: u32,
    pub defense: u32,
    pub attack_accuracy: u32,
    pub heal_per_second: u32,
    pub names: Vec<String>,
    pub sail: [AnimationId; 6],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Critter {
    pub object: Object,
    /// 1 to 10.
    pub size: u32,
    /// Eats smaller critters.
    pub carnivore: bool,
    /// Eats immovables with one of these attributes.
    pub herbivore: Vec<AttributeId>,
    /// Percent.
    pub appetite: u32,
    /// Percent.
    pub reproduction_rate: u32,
    pub programs: Vec<Program<CritterAction>>,
    pub walk: [AnimationId; 6],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TerrainKind {
    Arable,
    Walkable,
    Water,
    /// Lava: nothing gets there.
    Unreachable,
    Mineable,
    Unwalkable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Terrain {
    pub name: String,
    pub descname: String,
    pub kind: TerrainKind,
    pub valid_resources: Vec<ResourceId>,
    pub default_resource: Option<(ResourceId, u32)>,
    /// Terrains with a higher number are drawn over the edges of others.
    pub dither_layer: u32,
    /// Kelvin.
    pub temperature: u32,
    /// 0 to 1000.
    pub fertility: u32,
    /// 0 to 1000.
    pub humidity: u32,
    /// What terraforming makes of it, by category.
    pub enhancement: Vec<(String, TerrainId)>,
    /// Pictures of 64×64 pixels, frame by frame. A name with `?` stands for
    /// numbered files that were not there when the data was read.
    pub textures: Vec<String>,
    pub frame_time: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resource {
    pub name: String,
    pub descname: String,
    /// Geologists look for it.
    pub detectable: bool,
    /// Messages about it within this time and radius are shown only once.
    pub timeout_ms: u32,
    pub timeout_radius: u32,
    pub max_amount: u32,
    pub representative_image: String,
    /// The picture for amounts up to the number.
    pub editor_pictures: Vec<(u32, String)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tribe {
    pub name: String,
    pub descname: String,
    pub author: String,
    pub tooltip: String,
    pub icon: String,
    /// The add-on it comes from.
    pub addon: Option<String>,
    pub suited_for_ai: bool,
    pub starting_conditions: Vec<StartingCondition>,
    /// In the columns of the menus.
    pub wares: Vec<Vec<TribeWare>>,
    pub workers: Vec<Vec<TribeWorker>>,
    pub buildings: Vec<(BuildingId, HelpTexts)>,
    pub immovables: Vec<(ImmovableId, HelpTexts)>,
    /// The sign that a geologist leaves: for each resource the immovables for
    /// amounts up to a number. Without a resource: the sign for "nothing".
    pub resource_indicators: Vec<(Option<ResourceId>, Vec<(u32, ImmovableId)>)>,
    /// Value of the wares in the win condition "Collectors".
    pub collectors_points: Vec<(WareId, u32)>,
    /// Walks on roads; the second one helps on busy roads.
    pub carriers: Vec<WorkerId>,
    pub builder: WorkerId,
    pub geologist: WorkerId,
    pub soldier: WorkerId,
    pub ferry: WorkerId,
    pub ship: ShipId,
    pub port: BuildingId,
    pub scouts_house: BuildingId,
    /// `flag`, `frontier`, `pinned_note` and `bridge_<normal|busy>_<e|se|sw>`.
    pub animations: Vec<Animation>,
    pub bridge_height: u32,
    pub roads: Roads,
    pub warehouse_names: Vec<String>,
    pub texts: TribeTexts,
    /// Pictures of the toolbar by position, if the tribe has its own.
    pub toolbar: Vec<(String, String)>,
    /// Shortcuts for placing buildings.
    pub fastplace: Vec<(String, BuildingId)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TribeWare {
    pub ware: WareId,
    /// `None`: not made on demand.
    pub target_quantity: Option<u32>,
    /// For computer players.
    pub preciousness: u32,
    pub help: HelpTexts,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TribeWorker {
    pub worker: WorkerId,
    pub target_quantity: Option<u32>,
    pub preciousness: Option<u32>,
    pub help: HelpTexts,
}

/// Pictures of 64×16 pixels.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Roads {
    pub normal: Vec<String>,
    pub busy: Vec<String>,
    pub waterway: Vec<String>,
}

/// Texts that depend on the tribe's words for workers and soldiers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TribeTexts {
    pub worker_missing: String,
    pub workers_missing: String,
    pub worker_coming: String,
    pub workers_coming: String,
    pub experienced_worker_missing: String,
    pub experienced_workers_missing: String,
    /// Context for translating the next ones.
    pub soldier_context: String,
    /// One and many, with `%1%`, `%2%` and `%3%` for the numbers.
    pub soldiers: [[String; 2]; 4],
}

/// The menus of the map editor.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Editor {
    pub categories: Vec<EditorCategory>,
    pub resources: Vec<ResourceId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditorCategory {
    pub name: String,
    pub descname: String,
    pub picture: String,
    pub items_per_row: u32,
    pub items: EditorItems,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EditorItems {
    Critters(Vec<CritterId>),
    Immovables(Vec<ImmovableId>),
    Terrains(Vec<TerrainId>),
}

/// Position of a name in a sorted list.
fn position<T>(list: &[T], name: &str, of: fn(&T) -> &str) -> Option<u16> {
    let at = list.binary_search_by(|item| of(item).cmp(name)).ok()?;
    Some(at as u16)
}

impl Animation {
    /// The frame to show `time` milliseconds after the start.
    pub fn frame_at(&self, time: u32, frames: u32) -> u32 {
        let frame = time / self.frame_time.max(1);
        match self.play_once {
            true => frame.min(frames.saturating_sub(1)),
            false => frame % frames.max(1),
        }
    }
}

impl Object {
    pub fn animation(&self, name: &str) -> Option<&Animation> {
        let at = position(&self.animations, name, |a| &a.name)?;
        self.animations.get(usize::from(at))
    }
}

impl Data {
    /// How far a building works, from the nearest ring on.
    pub fn reach(&self, kind: BuildingId) -> Vec<u32> {
        let b = &self.buildings[kind.index()];
        let mut all = Vec::new();
        match &b.kind {
            BuildingKind::ProductionSite(site) | BuildingKind::TrainingSite(site, _) => {
                let worker = site.working_positions.first().map(|w| &self.workers[w.0.index()]);
                for action in site.programs.iter().flat_map(|p| &p.program.actions) {
                    match action {
                        SiteAction::Mine { radius, .. } | SiteAction::Construct { radius, .. } => all.push(*radius),
                        SiteAction::CallWorker { program, .. } => {
                            let actions = worker.and_then(|w| w.program(program)).into_iter().flat_map(|p| &p.actions);
                            all.extend(actions.filter_map(|a| match a {
                                WorkerAction::FindObject { radius, .. } => *radius,
                                WorkerAction::FindSpace { radius, .. } => Some(*radius),
                                _ => None,
                            }));
                        }
                        _ => {}
                    }
                }
            }
            _ => all.push(b.conquers()),
        }
        all.retain(|r| *r > 0);
        all.sort();
        all.dedup();
        all
    }

    pub fn ware(&self, name: &str) -> Option<WareId> {
        position(&self.wares, name, |w| &w.object.name).map(WareId)
    }

    pub fn worker(&self, name: &str) -> Option<WorkerId> {
        position(&self.workers, name, |w| &w.object.name).map(WorkerId)
    }

    pub fn building(&self, name: &str) -> Option<BuildingId> {
        position(&self.buildings, name, |b| &b.object.name).map(BuildingId)
    }

    pub fn immovable(&self, name: &str) -> Option<ImmovableId> {
        position(&self.immovables, name, |i| &i.object.name).map(ImmovableId)
    }

    pub fn ship(&self, name: &str) -> Option<ShipId> {
        position(&self.ships, name, |s| &s.object.name).map(ShipId)
    }

    pub fn critter(&self, name: &str) -> Option<CritterId> {
        position(&self.critters, name, |c| &c.object.name).map(CritterId)
    }

    pub fn terrain(&self, name: &str) -> Option<TerrainId> {
        position(&self.terrains, name, |t| &t.name).map(TerrainId)
    }

    pub fn resource(&self, name: &str) -> Option<ResourceId> {
        position(&self.resources, name, |r| &r.name).map(ResourceId)
    }

    pub fn attribute(&self, name: &str) -> Option<AttributeId> {
        position(&self.attributes, name, |a| a).map(AttributeId)
    }

    pub fn tribe(&self, name: &str) -> Option<&Tribe> {
        self.tribes.iter().find(|t| t.name == name)
    }

    /// The names of wares and workers do not overlap.
    pub fn item(&self, name: &str) -> Option<Item> {
        let ware = self.ware(name).map(Item::Ware);
        ware.or_else(|| self.worker(name).map(Item::Worker))
    }

    pub fn item_name(&self, item: Item) -> &str {
        match item {
            Item::Ware(id) => &self.wares[id.index()].object.name,
            Item::Worker(id) => &self.workers[id.index()].object.name,
        }
    }

    /// May a worker take a position for `wanted`? Higher ranks of the same
    /// profession may.
    pub fn can_act_as(&self, worker: WorkerId, wanted: WorkerId) -> bool {
        let mut rank = wanted;
        // A circle of ranks ends after all workers were seen.
        for _ in 0..self.workers.len() {
            if rank == worker {
                return true;
            }
            match self.workers[rank.index()].becomes {
                Some((next, _)) => rank = next,
                None => return false,
            }
        }
        false
    }
}

impl BuildingKind {
    /// The original's word for it.
    pub fn type_name(&self) -> &'static str {
        match self {
            BuildingKind::ProductionSite(_) => "productionsite",
            BuildingKind::TrainingSite(..) => "trainingsite",
            BuildingKind::MilitarySite(_) => "militarysite",
            BuildingKind::Warehouse(_) => "warehouse",
            BuildingKind::Market { .. } => "market",
            BuildingKind::ConstructionSite => "constructionsite",
            BuildingKind::DismantleSite => "dismantlesite",
        }
    }
}

impl Building {
    pub fn site(&self) -> Option<&ProductionSite> {
        match &self.kind {
            BuildingKind::ProductionSite(site) | BuildingKind::TrainingSite(site, _) => Some(site),
            _ => None,
        }
    }

    pub fn conquers(&self) -> u32 {
        match &self.kind {
            BuildingKind::MilitarySite(site) => site.conquers,
            BuildingKind::Warehouse(house) => house.conquers,
            _ => 0,
        }
    }

    pub fn vision(&self) -> u32 {
        self.vision_range.unwrap_or(self.conquers() + 4)
    }
}

impl ProductionSite {
    pub fn program(&self, name: &str) -> Option<&SiteProgram> {
        self.programs.iter().find(|p| p.program.name == name)
    }
}

impl Worker {
    pub fn program(&self, name: &str) -> Option<&Program<WorkerAction>> {
        self.programs.iter().find(|p| p.name == name)
    }
}

impl Immovable {
    /// An unknown program is `main`, as in the original.
    pub fn program(&self, name: &str) -> Option<&Program<ImmovableAction>> {
        let by_name = |name: &str| self.programs.iter().find(|p| p.name == name);
        by_name(name).or_else(|| by_name("main"))
    }
}
