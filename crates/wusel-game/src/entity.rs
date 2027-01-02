//! Entities: one id space (from 1, ids 1..6 reserved), lowest free id first,
//! ids reusable 31 ticks after death. The original has 65535 of them, which
//! is enough for eight players; here the list grows when it is full.

use crate::grid::Pos;
use crate::walk::Walker;
use serde::{Deserialize, Serialize};
use wusel_threads::pieces::Pieces;

pub type Id = u32;

/// Places that every match has from the beginning.
const USUAL: usize = 65536;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entity {
    pub id: Id,
    pub uid: u32,
    /// Player from 1 on (0 = nobody).
    pub owner: u8,
    pub tribe: u8,
    pub pos: Pos,
    pub alive: bool,
    pub health: i32,
    pub kind: Kind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Kind {
    Settler(Settler),
    Building(Building),
    Pile(Pile),
    /// A map object that changes over time (growing or felled tree).
    Deco(DecoObj),
    /// Ship, war machine or cart (vehicle.rs).
    Vehicle(crate::vehicle::Vehicle),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecoObj {
    pub obj: u16,
    pub stage: u8,
    /// Updates spent in the current stage.
    pub timer: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settler {
    /// Settler type.
    pub stype: u16,
    pub dir: u8,
    pub walker: Walker,
    /// Tick at which the current step started, and its duration.
    pub step_start: u32,
    pub step_ticks: u8,
    /// Previous cell (for rendering interpolation).
    pub from: Pos,
    /// Displacement value for other walkers' path costs: 0, 5 or 10.
    pub displacement: u8,
    /// Current animation (settler job part) and its start tick.
    pub anim: u16,
    pub anim_start: u32,
    /// Good carried (0 = none).
    pub carrying: u8,
    pub visible: bool,
    /// Position while doing "virtual" tasks inside/around a building.
    pub vpos: Option<Pos>,
    pub activity: Activity,
    /// Tick the settler became idle (offer-list order: most recent first).
    pub idle_since: u32,
    /// Building this settler works for (inhabitant/site worker), 0 = none.
    pub home: Id,
    /// Debug: wander to random targets.
    pub wander: bool,
    /// Carrier on strike (no bed).
    pub strike: bool,
}

impl Settler {
    pub fn new(stype: u16) -> Self {
        Settler {
            stype,
            dir: 2,
            walker: Walker::default(),
            step_start: 0,
            step_ticks: 0,
            from: Pos::default(),
            displacement: 0,
            anim: 0,
            anim_start: 0,
            carrying: 0,
            visible: true,
            vpos: None,
            activity: Activity::Idle,
            idle_since: 0,
            home: 0,
            wander: false,
            strike: false,
        }
    }

    /// A copy for whoever decides what he does next: without his way, which is most of the work.
    pub(crate) fn outline(&self) -> Settler {
        Settler { walker: self.walker.outline(), activity: self.activity.clone(), ..*self }
    }

    pub fn is_carrier(&self) -> bool {
        self.stype == crate::ids::settler::CARRIER || self.stype == crate::ids::settler::DONKEY
    }

    pub fn is_idle(&self) -> bool {
        matches!(self.activity, Activity::Idle)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Activity {
    Idle,
    /// Walking to a position, then becoming idle (or entering `home`).
    GoTo {
        to: Pos,
        enter: bool,
    },
    /// Executing a job list.
    Job(JobRun),
    /// Fetching a tool to become `profession`.
    Convert {
        profession: u16,
        tool_pile: Id,
        then: Id,
    },
    /// Digging at a construction site.
    Dig {
        site: Id,
        cell: Option<Pos>,
        until: u32,
    },
    /// Building at a construction site position.
    Build {
        site: Id,
        slot: u8,
        until: u32,
    },
    /// Under military control (soldiers, priests, recruits, tower doors);
    /// state in `Game::mil` (military.rs).
    Military,
    /// A specialist working on a player's order; state in
    /// `Game::specialists` (specialists.rs).
    Specialist,
    /// Trade bearer, ammunition courier or ferry passenger on the way; state
    /// in `Game::veh` (trade.rs, vehicle.rs).
    Courier,
    /// Dark Tribe workers, slaves, gardeners at work and manakopters; state
    /// in `Game::dark` (dark/).
    Dark,
}

/// A job list in progress.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JobRun {
    pub list: i32,
    pub node: usize,
    /// Tick the current node started and when it ends (timed tasks).
    pub started: u32,
    pub until: u32,
    /// Half-way action of the node already done.
    pub half_done: bool,
    /// Walking for the current node is in progress.
    pub walking: bool,
    pub building: Id,
    pub source: Id,
    pub dest: Id,
    pub target: Option<Pos>,
    pub good: u8,
    /// Origin of the *_VIRTUAL offsets (building hotspot or work target).
    pub anchor: Pos,
    /// Where the carrier accepted the job: only carriers have it.
    pub return_to: Option<Pos>,
    /// `target` carries a work reservation (world flag 0x20) of this job.
    pub reserved: bool,
    /// Where the worker stands to work on `target`.
    pub work: Option<Pos>,
}

impl JobRun {
    pub fn new(list: i32, building: Id, anchor: Pos) -> Self {
        JobRun {
            list,
            node: 0,
            started: 0,
            until: 0,
            half_done: false,
            walking: false,
            building,
            source: 0,
            dest: 0,
            target: None,
            good: 0,
            anchor,
            return_to: None,
            reserved: false,
            work: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum RoleState {
    NeedWorker,
    /// Worker assigned and walking to the door.
    WorkerComing,
    WorkCheck,
    /// Worker is executing a job list.
    Working,
    Rest {
        counter: u16,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Site {
    /// 2 levelling starts, 3 levelling, 4 levelled, 5 building.
    pub stage: u8,
    /// Cells whose height must change and their target heights.
    pub dig: Vec<(Pos, u8)>,
    pub level_total: u32,
    pub level_left: u32,
    pub max_diggers: u8,
    pub diggers: Vec<Id>,
    /// Builders by builder position slot.
    pub builders: Vec<(u8, Id)>,
    pub work_total: u32,
    pub work_done: u32,
    /// Material units consumed so far (boards, stone, gold).
    pub consumed: [u8; 3],
    pub cost: [u8; 3],
    /// Material piles (boards, stone, gold), 0 if not needed.
    pub piles: [Id; 3],
    /// A digger was ever assigned (material ordering starts then).
    pub digger_came: bool,
    /// For now its ground is levelled and nothing else happens ([`Command::LevelOnly`](crate::game::Command)).
    pub only_level: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Building {
    pub btype: u16,
    pub site: Option<Site>,
    /// Player's work switch.
    pub working: bool,
    pub priority: bool,
    /// Inhabitant (worker) id, 0 = none.
    pub worker: Id,
    pub worker_inside: bool,
    pub role: RoleState,
    /// Piles of the finished building, in buildingInfo order.
    pub piles: Vec<Id>,
    /// Working-area centre offset (from the hotspot).
    pub work_center: (i32, i32),
    /// Working-area search cursors per search kind (harvest, plant): (c0, c1).
    pub search: [(u32, u32); 2],
    /// The working area was empty the last time (for the message only).
    #[serde(skip)]
    pub warned: bool,
    /// Residence: carriers still to release.
    pub to_release: u16,
    /// Ranch herd, charcoal counter, the patient of a healer's hut etc.
    pub counter: u32,
    /// Storage area: accepted goods, bit per good id. (Other houses: see `eco::STARTED`.)
    pub accept: u64,
    /// Smiths: product of the running job, and the last selected product.
    pub product: u8,
    pub last_product: u8,
    /// Mines: work credits.
    pub credits: u16,
    /// Mines: outcomes of the last attempts (bit 0 = latest, 1 = success).
    pub history: u16,
    /// Mines: number of attempts recorded in `history` (max 15).
    pub history_len: u8,
    /// Goods it does not make now, as there are enough of them (`targets.rs`).
    pub enough: Vec<u8>,
    /// Fishermen: whether the last trips brought something, the last one first
    /// (only for the window of the building, `idle.rs`).
    pub catches: Vec<bool>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum PileRole {
    /// Output of a building.
    Production,
    /// Input of a building.
    Deliver,
    /// Loose stock placed by the map.
    Storage,
    /// Goods lying around; hauled to storage, deleted when empty.
    Anywhere,
    /// Slot of a storage area / market.
    Trade,
    /// Material of a construction site.
    Site,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pile {
    pub good: u8,
    pub amount: u8,
    /// Units promised to a carrier/worker.
    pub leaving: u8,
    /// Units on their way here.
    pub coming: u8,
    pub role: PileRole,
    /// Owning building (0 = none).
    pub building: Id,
}

impl Pile {
    pub fn available(&self) -> u8 {
        self.amount.saturating_sub(self.leaving)
    }

    /// There is room for one more; `limit`: the places of a pile.
    pub fn has_space(&self, limit: u8) -> bool {
        self.amount + self.coming < limit
    }

    /// Put `n` more down, as far as there is room.
    pub fn add(&mut self, n: u8, limit: u8) {
        self.amount = self.amount.saturating_add(n).min(limit.max(self.amount));
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(from = "Stored")]
pub struct Entities {
    slots: Pieces<Option<Entity>, 16>,
    lowest_free: usize,
    next_uid: u32,
    /// One past the highest slot ever used (bounds iteration).
    high: usize,
    /// By owner what is his, in id order: with many players nobody looks through the things of all
    /// the others. Of nobody (0) nothing is noted.
    #[serde(skip)]
    owned: Vec<Vec<Id>>,
}

/// What a savegame has of [`Entities`].
#[derive(Deserialize)]
#[serde(rename = "Entities")]
struct Stored {
    slots: Pieces<Option<Entity>, 16>,
    lowest_free: usize,
    next_uid: u32,
    high: usize,
}

impl From<Stored> for Entities {
    fn from(s: Stored) -> Self {
        let mut all = Self { slots: s.slots, lowest_free: s.lowest_free, next_uid: s.next_uid, high: s.high, owned: Vec::new() };
        let owners: Vec<(Id, u8)> = all.iter().map(|e| (e.id, e.owner)).collect();
        for (id, owner) in owners {
            all.note(id, owner);
        }
        all
    }
}

impl Default for Entities {
    fn default() -> Self {
        Self {
            slots: Pieces::of(None, USUAL),
            lowest_free: 7,
            next_uid: 1,
            high: 7,
            owned: Vec::new(),
        }
    }
}

impl Entities {
    fn note(&mut self, id: Id, owner: u8) {
        let owner = usize::from(owner);
        if owner == 0 {
            return;
        }
        if self.owned.len() <= owner {
            self.owned.resize_with(owner + 1, Vec::new);
        }
        let list = &mut self.owned[owner];
        if let Err(at) = list.binary_search(&id) {
            list.insert(at, id);
        }
    }

    fn forget(&mut self, id: Id, owner: u8) {
        if let Some(list) = self.owned.get_mut(usize::from(owner))
            && let Ok(at) = list.binary_search(&id)
        {
            list.remove(at);
        }
    }

    /// Whoever changes the owner does it here.
    pub fn set_owner(&mut self, id: Id, owner: u8) {
        let Some(e) = self.get_mut(id) else { return };
        let old = std::mem::replace(&mut e.owner, owner);
        if old != owner {
            self.forget(id, old);
            self.note(id, owner);
        }
    }

    /// What `owner` has, in id order (as [`Entities::iter`] would find it).
    pub fn of(&self, owner: u8) -> impl Iterator<Item = &Entity> {
        let noted = self.owned.get(usize::from(owner)).map_or(&[][..], |l| l);
        let nobody = self.slots.iter().take(if owner == 0 { self.high } else { 0 });
        noted.iter().filter_map(|&id| self.get(id)).chain(nobody.flatten().filter(|e| e.owner == 0))
    }

    pub fn create(&mut self, owner: u8, tribe: u8, pos: Pos, kind: Kind) -> Option<Id> {
        let free = (self.lowest_free..self.slots.len()).find(|&i| self.slots[i].is_none());
        let id = free.unwrap_or(self.slots.len());
        if id == self.slots.len() {
            (0..USUAL / 4).for_each(|_| self.slots.push(None));
        }
        self.lowest_free = id + 1;
        self.high = self.high.max(id + 1);
        let uid = self.next_uid;
        self.next_uid += 1;
        self.slots[id] = Some(Entity {
            id: id as Id,
            uid,
            owner,
            tribe,
            pos,
            alive: true,
            health: 0,
            kind,
        });
        self.note(id as Id, owner);
        Some(id as Id)
    }

    /// Release the slot (after the 31-tick grace period).
    pub fn destroy(&mut self, id: Id) {
        if let Some(e) = self.slots[id as usize].take() {
            self.forget(id, e.owner);
        }
        self.lowest_free = self.lowest_free.min(id as usize);
    }

    pub fn get(&self, id: Id) -> Option<&Entity> {
        self.slots.get(id as usize)?.as_ref()
    }

    pub fn get_mut(&mut self, id: Id) -> Option<&mut Entity> {
        self.slots.get_mut(id as usize)?.as_mut()
    }

    /// All entities in id order.
    pub fn iter(&self) -> impl Iterator<Item = &Entity> {
        self.slots.iter().take(self.high).flatten()
    }

    pub fn settler(&self, id: Id) -> Option<&Settler> {
        match &self.get(id)?.kind {
            Kind::Settler(s) => Some(s),
            _ => None,
        }
    }

    pub fn settler_mut(&mut self, id: Id) -> Option<&mut Settler> {
        match &mut self.get_mut(id)?.kind {
            Kind::Settler(s) => Some(s),
            _ => None,
        }
    }

    pub fn building(&self, id: Id) -> Option<&Building> {
        match &self.get(id)?.kind {
            Kind::Building(b) => Some(b),
            _ => None,
        }
    }

    pub fn building_mut(&mut self, id: Id) -> Option<&mut Building> {
        match &mut self.get_mut(id)?.kind {
            Kind::Building(b) => Some(b),
            _ => None,
        }
    }

    pub fn pile(&self, id: Id) -> Option<&Pile> {
        match &self.get(id)?.kind {
            Kind::Pile(p) => Some(p),
            _ => None,
        }
    }

    pub fn pile_mut(&mut self, id: Id) -> Option<&mut Pile> {
        match &mut self.get_mut(id)?.kind {
            Kind::Pile(p) => Some(p),
            _ => None,
        }
    }

    pub fn vehicle(&self, id: Id) -> Option<&crate::vehicle::Vehicle> {
        match &self.get(id)?.kind {
            Kind::Vehicle(v) => Some(v),
            _ => None,
        }
    }

    pub fn vehicle_mut(&mut self, id: Id) -> Option<&mut crate::vehicle::Vehicle> {
        match &mut self.get_mut(id)?.kind {
            Kind::Vehicle(v) => Some(v),
            _ => None,
        }
    }

    pub fn ids(&self) -> Vec<Id> {
        self.iter().map(|e| e.id).collect()
    }
}
