//! The game: state, deterministic tick, commands.

use crate::entity::{Activity, Entities, Id, Kind, Pile, PileRole, Settler};
use crate::grid::Pos;
use crate::ids::good;
use crate::rng::Rand16;
use crate::rules::Rules;
use crate::sched::Scheduler;
use crate::tiling::Tiling;
use crate::world::{World, cost, flag};
use wusel_formats::map::MapFile;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Ticks per game second.
pub const TICKS_PER_SECOND: u32 = 14;
/// The same for whatever turns ticks into time.
pub const BEAT: crate::beat::Beat = crate::beat::Beat::new(TICKS_PER_SECOND);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Command {
    /// Debug: let a player's settlers wander to random targets.
    Wander { player: u8, on: bool },
    /// Send a settler to a cell.
    Move { id: Id, to: Pos },
    /// Place a construction site.
    Build { player: u8, btype: u16, at: Pos },
    /// Demolish a building or site.
    Demolish { id: Id },
    /// Stop/start a building or site.
    SetWorking { id: Id, on: bool },
    /// Change the wanted number of diggers/builders/specialists (delta).
    WantSpecialists { player: u8, stype: u16, delta: i16 },
    /// Storage area: accept a good or not.
    SetStorageAccept { id: Id, good: u8, on: bool },
    /// Tool order count 0..99, 100 = produce continuously.
    SetToolOrder { player: u8, good: u8, count: u8 },
    /// Weapon order count 0..99, 100 = continuously.
    SetWeaponOrder { player: u8, good: u8, count: u8 },
    /// Weaponsmith automatic production share of a weapon, 0..100 %.
    SetWeaponPercent { player: u8, good: u8, percent: u8 },
    /// Weaponsmith automatic production on/off.
    SetAutoWeapons { player: u8, on: bool },
    /// Supply distribution weight 0..100 of (consumer building type, good).
    SetSupplyWeight {
        player: u8,
        btype: u16,
        good: u8,
        weight: u8,
    },
    /// Transport priority edit.
    MoveTransportPriority {
        player: u8,
        good: u8,
        to: PriorityMove,
    },
    /// Minimum number of carriers kept free.
    SetMinCarriers { player: u8, count: u16 },
    /// Move a building's working-area centre.
    SetWorkArea { id: Id, at: Pos },
    /// Move units; flags: 1 patrol, 2 append, 4 forced move (no
    /// fighting), 8 guard (see `orders::mv`).
    MoveUnits {
        player: u8,
        ids: Vec<Id>,
        to: Pos,
        flags: u8,
    },
    /// Military building menu: soldier wishes.
    TowerCommand {
        id: Id,
        op: crate::military::TowerOp,
    },
    /// Barracks: change recruitment order `slot` 0..9 by `delta`.
    RecruitOrder { id: Id, slot: u8, delta: i16 },
    /// Assign control group 0..9.
    SetGroup { player: u8, group: u8, ids: Vec<Id> },
    /// A priest casts spell 0..7 at a cell.
    CastSpell { priest: Id, spell: u8, at: Pos },
    /// Alliance of a player (lobby/script; host only).
    SetAlliance { player: u8, alliance: u8 },
    /// Script/AI fighting-strength override in percent (host only).
    SetFightingStrength { player: u8, percent: u8 },
    /// Computer control of a player (host only): level 0 = human, 1..3
    /// = AI difficulty.
    SetAi { player: u8, level: u8 },
    /// Send specialists (geologist, pioneer, thief, saboteur, gardener)
    /// to work at a cell (specialists.rs).
    MoveSpecialists { player: u8, ids: Vec<Id>, to: Pos },
    /// Turn selected specialists back into carriers.
    DismissSpecialists { player: u8, ids: Vec<Id> },
    // ---- vehicles, ships and trade (vehicle.rs, workshop.rs, trade.rs)
    /// Workshop (vehicle hall, shipyard): change the order count of vehicle
    /// type `vtype` (1..5, `vehicle::vt`) by `delta`.
    WorkshopOrder { id: Id, vtype: u8, delta: i16 },
    /// Move vehicles (ships, war machines, carts) to a cell; ships aim for
    /// the nearest navigable water cell.
    MoveVehicles { player: u8, ids: Vec<Id>, to: Pos },
    /// War machines / warships: attack the target near `at`.
    VehicleAttack { player: u8, ids: Vec<Id>, at: Pos },
    /// Vehicles stop and drop their orders.
    StopVehicles { player: u8, ids: Vec<Id> },
    /// War machine / warship: automatic ammunition take-up on/off.
    SetVehicleAutoAmmo { id: Id, on: bool },
    /// War machine / warship: carriers bring the missing ammunition.
    RequestAmmo { id: Id },
    /// Destroy an own vehicle.
    DestroyVehicle { id: Id },
    /// Settlers and wheeled vehicles walk to a ferry and board it.
    BoardFerry { player: u8, ferry: Id, ids: Vec<Id> },
    /// A ferry (or transport ship) unloads its passengers at the shore.
    UnloadFerry { id: Id },
    /// Market place / port: trade destination (another own trade building, 0 = none).
    SetTradeTarget { id: Id, target: Id },
    /// Market place / port: export order of a good (0..99, 100 = continuously).
    SetTradeOrder { id: Id, good: u8, count: u8 },
    /// Dark Tribe: set the temple order count of slot 0..4 (`dark::ORDER_SLOTS`;
    /// "set to", 100 = endless).
    DarkTempleOrder { player: u8, slot: u8, count: u8 },
    /// Send gardeners / dark gardeners (shamans: move) to work around a cell.
    DarkWork { player: u8, ids: Vec<Id>, at: Pos },
    /// Units and slaves board a manakopter (walking to it first).
    DarkBoard {
        player: u8,
        kopter: Id,
        ids: Vec<Id>,
    },
    /// A manakopter flies to a cell (and lands there).
    DarkFly { kopter: Id, to: Pos },
    /// A landed manakopter unloads its passengers.
    DarkUnload { kopter: Id },
    /// A shaman casts at a cell: 0 = enslave, 2 = rot crops, 7 = teleport a
    /// pile of boards/iron bars to the manakopter hall.
    DarkShamanCast { shaman: Id, spell: u8, at: Pos },
    /// Toggle a construction site's priority.
    SitePriority { id: Id },
    /// Foundation cart: found a settlement where it stands.
    FoundSettlement { id: Id },
    /// Turn an ordinary cart into a foundation cart that orders its pioneers,
    /// carriers and goods.
    MorphFoundationCart { id: Id },
    /// The computer player of the rules plays for `player` the way somebody
    /// outside wants (host only, `ai/steer.rs`). It starts if it does not play
    /// yet; `level` 1..3 as for `SetAi`.
    SteerAi { player: u8, level: u8, steer: crate::ai::steer::Steer },
    /// It attacks at once with up to `squads` squads, whatever it thinks of
    /// it (`target` 0: any enemy); 0 squads: it breaks off (host only).
    AiAttack { player: u8, target: u8, squads: u8 },
    /// So much of a good shall lie in stock (`targets.rs`), 0 = no matter.
    SetTarget { player: u8, good: u8, amount: u8 },
    /// A player has had enough (`agreed.rs`).
    GiveUp { player: u8 },
    /// Another place in the line of the ordered tools (`Tweaks::tool_line`).
    MoveToolOrder { player: u8, good: u8, to: PriorityMove },
    /// Pioneers take the land all the way from where they stand to a cell; those who are on such a
    /// way go on to it afterwards (`Tweaks::pioneer_ways`).
    PioneerWay { player: u8, ids: Vec<Id>, to: Pos },
    /// What this player's screen tells the script of the map (`screen.rs`).
    Screen { player: u8, news: crate::screen::News },
    /// [`Command::WantSpecialists`] for the part of the land around a cell: only who is free there
    /// learns (or forgets) the trade.
    WantHere { player: u8, stype: u16, delta: i16, at: Pos },
    /// All who are under way for a trade building turn round (`Tweaks::trade_both_ways`).
    CallBack { id: Id },
    /// Geologists look at a mountain with their signs close together or far apart, whatever the
    /// match has set for all: `room` as in `Tweaks::sign_room`, which must not be 0 for it.
    Probe { player: u8, ids: Vec<Id>, to: Pos, room: u8 },
    /// Whoever is loaded at a trade building sets out with what he has (`Tweaks::trade_both_ways`).
    SendOff { id: Id },
    /// A player gives up for good, whatever was agreed ([`Agreed::given_up`](crate::agreed::Agreed)):
    /// his towers and houses fall, his land is free, and his people stand still where they are.
    Fall { player: u8 },
    /// Everything he has is gone, his people, too; also after he has lost.
    Vanish { player: u8 },
    /// Only the ground of a building site is levelled for now (`Tweaks::level_first`); nothing is
    /// brought and nobody builds there until the player turns it off again.
    LevelOnly { id: Id, on: bool },
    /// Ferries with somebody aboard sail to the shore nearest to a place and let them out there, on
    /// the land it is on (`Tweaks::unload_there`). Manakopters of `Tweaks::dark_full` fly there.
    UnloadAt { player: u8, ids: Vec<Id>, to: Pos },
    /// Dark gardeners look for work wherever there is some (`Command::DarkWork`: in a circle).
    DarkRoam { player: u8, ids: Vec<Id> },
    /// All swordsmen (slot 0) or bowmen (slot 1) of a Dark Tribe get to the next level, also those who
    /// come later.
    DarkUpgrade { player: u8, slot: u8 },
    /// One of those aboard gets out of a docked manakopter.
    DarkLeave { kopter: Id, id: Id },
}

/// What a player wants of the free people in one part of their land ([`Command::WantHere`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wanted {
    pub at: Pos,
    pub stype: u16,
    pub n: i16,
}

/// Transport priority edits.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum PriorityMove {
    Top,
    Bottom,
    Up,
    Down,
}

/// So many of a tool were ordered; 100 is "always".
const COUNTED: std::ops::Range<u8> = 1..100;

impl PlayerState {
    /// The tools of which a number was ordered, the next one first.
    pub fn tool_line(&self) -> Vec<u8> {
        let counted = |g: &u8| self.tool_orders.get(usize::from(*g)).is_some_and(|n| COUNTED.contains(n));
        let mut line: Vec<u8> = self.tool_rank.iter().copied().filter(counted).collect();
        let others: Vec<u8> = (0..self.tool_orders.len() as u8).filter(|g| counted(g) && !line.contains(g)).collect();
        line.extend(others);
        line
    }
}

/// Apply a transport priority edit to the rank list (rank 1 first).
pub fn move_priority(order: &mut Vec<u8>, good: u8, to: PriorityMove) {
    let Some(r) = order.iter().position(|&g| g == good) else {
        return;
    };
    match to {
        PriorityMove::Top => {
            order.remove(r);
            order.insert(0, good);
        }
        PriorityMove::Bottom => {
            order.remove(r);
            order.push(good);
        }
        PriorityMove::Up => {
            if r > 0 {
                order.swap(r, r - 1);
            }
        }
        PriorityMove::Down => {
            if r + 1 < order.len() {
                order.swap(r, r + 1);
            }
        }
    }
}

impl Command {
    /// Player whose property the command touches (for permission checks).
    fn player(&self, g: &Game) -> Option<u8> {
        match *self {
            Command::Wander { player, .. }
            | Command::Build { player, .. }
            | Command::WantSpecialists { player, .. }
            | Command::SetToolOrder { player, .. }
            | Command::MoveToolOrder { player, .. }
            | Command::PioneerWay { player, .. }
            | Command::Probe { player, .. }
            | Command::SetWeaponOrder { player, .. }
            | Command::SetWeaponPercent { player, .. }
            | Command::SetAutoWeapons { player, .. }
            | Command::SetSupplyWeight { player, .. }
            | Command::MoveTransportPriority { player, .. }
            | Command::SetMinCarriers { player, .. }
            | Command::SetTarget { player, .. }
            | Command::MoveUnits { player, .. }
            | Command::SetGroup { player, .. }
            | Command::MoveSpecialists { player, .. }
            | Command::DismissSpecialists { player, .. }
            | Command::MoveVehicles { player, .. }
            | Command::VehicleAttack { player, .. }
            | Command::StopVehicles { player, .. }
            | Command::BoardFerry { player, .. }
            | Command::UnloadAt { player, .. }
            | Command::DarkTempleOrder { player, .. }
            | Command::DarkWork { player, .. }
            | Command::DarkRoam { player, .. }
            | Command::DarkUpgrade { player, .. }
            | Command::DarkBoard { player, .. }
            | Command::Screen { player, .. }
            | Command::WantHere { player, .. }
            | Command::GiveUp { player }
            | Command::Fall { player }
            | Command::Vanish { player } => Some(player),
            Command::WorkshopOrder { id, .. }
            | Command::SetVehicleAutoAmmo { id, .. }
            | Command::RequestAmmo { id }
            | Command::DestroyVehicle { id }
            | Command::UnloadFerry { id }
            | Command::SetTradeTarget { id, .. }
            | Command::SetTradeOrder { id, .. }
            | Command::CallBack { id }
            | Command::SendOff { id } => g.entities.get(id).map(|e| e.owner),
            Command::DarkFly { kopter: id, .. }
            | Command::DarkUnload { kopter: id }
            | Command::DarkLeave { kopter: id, .. }
            | Command::DarkShamanCast { shaman: id, .. } => g.entities.get(id).map(|e| e.owner),
            Command::SetAlliance { .. }
            | Command::SetFightingStrength { .. }
            | Command::SetAi { .. }
            | Command::SteerAi { .. }
            | Command::AiAttack { .. } => None,
            Command::CastSpell { priest: id, .. }
            | Command::TowerCommand { id, .. }
            | Command::RecruitOrder { id, .. } => g.entities.get(id).map(|e| e.owner),
            Command::Move { id, .. }
            | Command::Demolish { id }
            | Command::SetWorking { id, .. }
            | Command::SitePriority { id }
            | Command::LevelOnly { id, .. }
            | Command::FoundSettlement { id }
            | Command::MorphFoundationCart { id }
            | Command::SetStorageAccept { id, .. }
            | Command::SetWorkArea { id, .. } => g.entities.get(id).map(|e| e.owner),
        }
    }

    /// The place the command names, if it names one.
    fn place(&self) -> Option<Pos> {
        match *self {
            Command::Move { to, .. }
            | Command::MoveUnits { to, .. }
            | Command::MoveSpecialists { to, .. }
            | Command::PioneerWay { to, .. }
            | Command::Probe { to, .. }
            | Command::MoveVehicles { to, .. }
            | Command::UnloadAt { to, .. }
            | Command::DarkFly { to, .. } => Some(to),
            Command::Build { at, .. }
            | Command::SetWorkArea { at, .. }
            | Command::WantHere { at, .. }
            | Command::CastSpell { at, .. }
            | Command::VehicleAttack { at, .. }
            | Command::DarkWork { at, .. }
            | Command::DarkShamanCast { at, .. } => Some(at),
            _ => None,
        }
    }
}

/// Per-player economy state and settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerState {
    pub tribe: u8,
    pub start: Pos,
    /// Goods in transport priority order (rank 1 first).
    pub transport: Vec<u8>,
    /// Deliveries per building type (supply distribution round robin).
    pub delivered: Vec<u16>,
    /// Never convert carriers below this number.
    pub min_carriers: u16,
    /// Wanted change of diggers / builders.
    pub want_diggers: i16,
    pub want_builders: i16,
    /// Sites whose levelling is not finished (max 30).
    pub levelling_sites: u16,
    /// Wanted change of specialists 46..=50 (saboteur, pioneer, thief, geologist, gardener).
    pub want_special: Vec<i16>,
    /// Supply distribution weights (consumer building type, good) → 0..100.
    pub supply: BTreeMap<(u16, u8), u8>,
    /// Tool / weapon orders per good (0..99, 100 = continuously).
    pub tool_orders: Vec<u8>,
    /// The ordered tools in the order in which they were asked for ([`Self::tool_line`]).
    pub tool_rank: Vec<u8>,
    pub weapon_orders: Vec<u8>,
    /// Weaponsmith automatic production shares per good, and switch.
    pub weapon_pct: Vec<u8>,
    pub auto_weapons: bool,
    /// Weapons produced so far per good (automatic production counters).
    pub weapons_made: Vec<u32>,
    /// Beds for carriers.
    pub beds: u32,
    /// Mana (current, total collected).
    pub mana: u32,
    pub mana_total: u32,
    /// Goods produced per good type (statistics).
    pub produced: Vec<u32>,
    pub tally: crate::tally::Tally,
    /// How much of each good shall lie in stock (`targets.rs`), 0 = no matter.
    pub targets: Vec<u8>,
    /// Wanted changes in single parts of the land, beside those above that are for all of it.
    pub wanted: Vec<Wanted>,
}

/// A house or site that is gone: pulled down by its owner, or destroyed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fall {
    pub at: Pos,
    pub btype: u16,
    /// It took much ground.
    pub big: bool,
    pub destroyed: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Game {
    pub tick: u32,
    pub rng: Rand16,
    pub world: World,
    pub entities: Entities,
    pub sched: Scheduler,
    pub players: Vec<PlayerState>,
    /// World-time cursor cell index.
    pub cursor: u32,
    /// Transport requests per good: building ids in order.
    pub requests: Vec<Vec<Id>>,
    /// Derived pathfinding data; rebuilt after loading.
    #[serde(skip)]
    pub tiling: Option<Tiling>,
    /// From a savegame before format 6: `rebuild_derived` puts the ground around objects right.
    #[serde(skip)]
    pub(crate) old_ground: bool,
    /// See [`Game::set_ahead`].
    #[serde(skip)]
    pub(crate) ahead: u32,
    /// See [`Game::set_steeper`].
    #[serde(skip)]
    pub(crate) steeper: u32,
    #[serde(skip)]
    pub rules: Option<Arc<Rules>>,
    /// Map script state: Lua, events, lost/won flags.
    pub script: crate::script::ScriptState,
    /// Military, territory, magic (military.rs).
    #[serde(default)]
    pub mil: crate::military::Military,
    /// Computer players (ai/).
    #[serde(default)]
    pub ai: crate::ai::Ai,
    /// Wild animals (animals.rs).
    #[serde(default)]
    pub animals: crate::animals::Animals,
    /// Specialists under orders, disguises (specialists.rs).
    #[serde(default)]
    pub specialists: crate::specialists::Specialists,
    /// Squad-leader groups (squad.rs).
    #[serde(default)]
    pub squads: crate::squad::Squads,
    /// Running effects of the non-military spells (spells.rs).
    #[serde(default)]
    pub spells: crate::spells::SpellState,
    /// Work-position offset of the last working-area search; set by
    /// `search_area`, read right after by the job start.
    #[serde(skip)]
    pub(crate) work_offset: (i32, i32),
    /// What this tick has to tell the players: whom, where, what.
    #[serde(skip)]
    pub notices: Vec<(u8, Pos, crate::notices::Notice)>,
    /// What a script may ask for (happened.rs).
    #[serde(skip)]
    pub(crate) happened: Vec<crate::happened::Happened>,
    /// Whose doing it is that a building falls now; 0: nobody's.
    #[serde(skip)]
    pub(crate) culprit: u8,
    /// See [`Game::many_houses`]: everybody who is on his way with goods or to fetch some.
    #[serde(skip)]
    pub(crate) underway: Option<Vec<Id>>,
    /// What began at a house in this tick, for those who look at it: the `TRIGGER_*` that a step
    /// of its worker's list names, or [`crate::ids::HERD`].
    #[serde(skip)]
    pub stirs: Vec<(Id, i32)>,
    /// Houses that fell in this tick, for those who look on.
    #[serde(skip)]
    pub falls: Vec<Fall>,
    /// Opt-in time per phase of `step` (profiling; see `PROF_PHASES`).
    #[serde(skip)]
    pub prof: Option<Box<[std::time::Duration; PROF_PHASES.len()]>>,
    /// Since when a building waits for a good and when it asked last, in ticks; only in the
    /// balanced order of transports (haul.rs).
    pub(crate) waits: BTreeMap<(Id, u8), (u32, u32)>,
    /// Vehicles, ships, workshops and trade (vehicle.rs).
    #[serde(default)]
    pub veh: crate::vehicle::VehicleState,
    /// Dark Tribe: dark land, temples, farms, shamans, manakopters (dark/).
    #[serde(default)]
    pub dark: crate::dark::DarkState,
    /// Player 1's exploration, kept once a script switches on the land
    /// explored check (`Game.EnableLandExploredCheck`). Campaign maps
    /// only: player 1 is their human seat, so the result does not
    /// depend on which client asks.
    #[serde(default)]
    pub explore: Option<Box<crate::fog::Fog>>,
    /// Rule changes beyond the original this game was started with.
    #[serde(default)]
    pub tweaks: Tweaks,
    /// What a script does not let players build and train (forbidden.rs).
    #[serde(default)]
    pub forbidden: Vec<crate::forbidden::Forbidden>,
    /// What a script lets players see (scripted.rs).
    #[serde(default)]
    pub revealed: Vec<crate::scripted::Revealed>,
    /// Who sees for the guests besides their towers (guests.rs). Only for pictures, so it is not
    /// saved: the match says it again.
    #[serde(skip)]
    pub guest_eyes: Vec<crate::guests::Eye>,
}

/// Rule changes beyond the original game (the engine's gameplay options),
/// fixed when a game starts. Part of the state, so savegames, replays and
/// network snapshots carry them. All zero is the original game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tweaks {
    /// The transport pass goes round again as long as there are carriers, not just once: one piece
    /// per good (the original's goods jam, coal above all), see `haul.rs`.
    pub transport_plus: bool,
    /// How many settlers a player can have, and what else ended in the original where its memory
    /// did (`Game::widened`): 0 as there, 1 twice, 2 four times as many, 3 no limit.
    pub settler_limit: u8,
    /// Orders reach all selected units, not only 100.
    pub big_selection: bool,
    /// People who walk in a ring and wait for each other change places after a
    /// while. (In the original they stand there for ever.)
    pub make_way: bool,
    /// Computer players that are stuck do something about it (`PlayerAi::sturdy`). (The
    /// original's then stand still for the rest of the match.)
    pub sturdy_computers: bool,
    /// What such computer players leave alone, on whose maps or by whose wish: towers nobody needs
    /// any more stay, nobody is sent out to take land without towers, and whoever hurts them is no
    /// enemy before the time of the first attack.
    pub keeps_towers: bool,
    pub no_pioneers: bool,
    pub never_provoked: bool,
    /// Archers and other shooters run away from an enemy who came too close. (The original's
    /// always run to the left, wherever he stands.)
    pub archers_retreat: bool,
    /// The signs of the geologists stay until somebody builds there. (The original's vanish
    /// after a while.)
    pub signs_stay: bool,
    /// Players can say how much of a good they want in stock (`targets.rs`).
    pub stock_targets: bool,
    /// Whoever has no tower left is not out yet: the match says when
    /// (`wusel_match::race`).
    pub towers_decide_later: bool,
    /// Guests with the economy of Settlers III may have mines for stones, and with them in
    /// the match the mountains of a map with few stones got some when it began (`granite.rs`).
    pub stone_mine: bool,
    /// A blow a soldier has begun hurts even if he gets a new order before it is over. (In
    /// the original it is played to its end and does nothing.)
    pub blow_counts: bool,
    /// Market places and ports call bearers for their own goods while others bring goods to
    /// them, and keep room for what comes. (The original's wait until nobody comes any more.)
    /// Whoever carries goods from there to another one can be called back, and whoever is still
    /// being loaded can be sent off.
    pub trade_both_ways: bool,
    /// What a market place or port is to send in a certain number goes there before any workshop
    /// gets of it (not what is sent without end).
    pub trade_first: bool,
    /// Room between two signs of geologists: 0 a cell as in the original, 1 none, 2 three cells.
    /// With 1 and 2 the first one stands where he is sent to, not above it.
    pub sign_room: u8,
    /// Small mistakes of the original put right: a site that was stopped after its last material
    /// was used up is finished; builders on their way turn back when nothing is left to do; the
    /// ground of a house is flat when the levelling is over; what remains of a house lies beside
    /// its place; a stopped site that gets priority goes on; barracks take the carrier nearest
    /// to their door; a shot at what is gone by then costs nothing; machines attack a house
    /// wherever the order points at it; lookout towers report machines, too; a tree somebody was
    /// felling stands again when he goes; priests step out beside a crowded door; trees and stones
    /// above ore can be cut, and the ore stays; towers of computer players take no land from a
    /// person on their side; what is to leave a market place or port shares all its places, not
    /// three for each good, and goods that nobody fetches there are put beside it when others find
    /// no place; what was brought to a stopped site or house is carried away; of two equal armies none
    /// wins more often because of the side it stands on.
    pub small_repairs: bool,
    /// Building sites get their goods before finished buildings. (In the original they ask with
    /// a high number, too, but that of nearly every other building is higher by an overflow.)
    pub sites_first: bool,
    /// Which goods are carried first when there are not enough carriers: 0 as in the original,
    /// 1 balanced (`haul.rs`). Beside it [`LIMIT_GROWS`].
    pub transport_order: u8,
    /// Whoever was cured at a healer's hut goes where its working area was moved to, and makes room
    /// for the next one. (In the original he stays, and the area says where the healer looks.)
    pub healed_leave: bool,
    /// Damaged houses get better by themselves, not only towers.
    pub houses_heal: bool,
    /// Workshops, market places and ports take orders while they are still built. (Stores, working
    /// areas and barracks need nothing for it: what is set there stays.)
    pub site_settings: bool,
    /// The toolsmiths make the tools in the order in which they were asked for, one kind after the
    /// other; those without a number when nothing else is left. (In the original one of each kind
    /// in turns.)
    pub tool_line: bool,
    /// Pioneers take the land along a way as well ([`Command::PioneerWay`]).
    pub pioneer_ways: bool,
    /// Pioneers take the land at an ally's border, too, not only at an enemy's.
    pub pioneers_allies: bool,
    /// Whoever lived in a house that falls puts his tool down and becomes a carrier (1); whoever
    /// dies leaves his behind as well (2). In the original they keep their trade, and a tool is
    /// lost with its owner.
    pub tools_left: u8,
    /// New priests go where the player has set the place for them, as new soldiers do.
    pub priests_place: bool,
    /// No option: players who have lost still give orders, as in matches from before format 9.
    pub beaten_command: bool,
    /// A script decides who wins and who is out, not the usual rule
    /// (`wusel_match::script`).
    pub script_decides: bool,
    /// Map scripts have the words of the Settlers United plugin, too (`script_api::su`).
    pub united_scripts: bool,
    /// Archers of all tribes shoot equally fast. (In the original a shot lasts as long as the
    /// pictures of it, and some tribes have one more or less.)
    pub archers_alike: bool,
    /// Everybody begins with a fighting strength of 25 %, however many players there are. Off in
    /// missions; what a map says itself counts in any case.
    pub quarter_strength: bool,
    /// What a spell turns into another good while it is in stock lies beside the store afterwards. In
    /// the original a whole pile becomes the other good in its place.
    pub converted_beside: bool,
    /// Ways and bare earth of the map stay for ever, and the earth under a building as long as it
    /// stands; a road that carriers have trodden always goes again when nobody uses it. In the
    /// original all of them become grass as soon as somebody has walked there often enough.
    pub lasting_ground: bool,
    /// The ground of a building site can be levelled now and the house built later
    /// ([`Command::LevelOnly`]).
    pub level_first: bool,
    /// Only as many walk to a ferry or manakopter as it has seats, also where the ferry lies too far
    /// away from the shore, and a sign at it says who would. In the original everybody walks there.
    pub seats_count: bool,
    /// Ferries can be told where to let people out ([`Command::UnloadAt`]). In the original they only do
    /// it where they are.
    pub unload_there: bool,
    /// Who plays the Dark Tribe has the rules of `dark/full.rs`, and not those with towers and a slave camp of
    /// the matches before (`dark/play.rs`). Settled when the match begins: `DarkPlayer::full`.
    pub dark_full: bool,
    /// What the players have agreed on (`agreed.rs`).
    pub agreed: crate::agreed::Agreed,
}

/// Added to [`Tweaks::transport_order`] (a savegame has room for it there): of a good that many wait
/// for more transports begin than in the original. Nothing for orders that have no such limit.
pub const LIMIT_GROWS: u8 = 2;

impl Tweaks {
    /// The balanced order of transports.
    pub fn balanced(&self) -> bool {
        self.transport_order & !LIMIT_GROWS != 0
    }

    /// The transports of the original, but more of them where goods are jammed.
    pub fn limit_grows(&self) -> bool {
        self.transport_order & LIMIT_GROWS != 0 && !self.balanced() && !self.transport_plus
    }
}

/// Units one order reaches in the original (`Tweaks::big_selection`: all of them).
pub const MAX_GROUP: usize = 100;
/// The middle of a working area is nearer to its building than this.
pub const WORK_AREA_REACH: i32 = 60;

/// Phases timed by `Game::prof`.
pub const PROF_PHASES: [&str; 11] = [
    "commands",
    "military",
    "squads+spells",
    "vehicles",
    "dark",
    "entities",
    "economy pass",
    "specialists+cursor",
    "ai",
    "script",
    "animals",
];

impl Game {
    /// New game from a map alone: the embedded script (if any) runs, empty
    /// maps get start resources. All players start human (enable computer
    /// players with `set_ai` / `Command::SetAi`).
    pub fn from_map(map: &MapFile, rules: Arc<Rules>) -> wusel_formats::Result<Self> {
        Self::new_game(map, rules, crate::script::GameSetup::from_map(map), false, &[])
    }

    /// Like `from_map`; `tribes[i]` (if given) is player i+1's tribe for map
    /// slots whose tribe is chosen in the lobby (map tribe 255).
    pub fn from_map_with_tribes(
        map: &MapFile,
        rules: Arc<Rules>,
        tribes: &[u8],
    ) -> wusel_formats::Result<Self> {
        let mut setup = crate::script::GameSetup::from_map(map);
        setup.tribes = tribes.to_vec();
        Self::new_game(map, rules, setup, false, &[])
    }

    /// New game from a map file: also resolves external scripts (campaign,
    /// tutorial, `$dir$` redirects) from the game's `Script` directory.
    /// The map's computer slots get AI players.
    pub fn from_map_path(
        map: &MapFile,
        path: &std::path::Path,
        rules: Arc<Rules>,
    ) -> wusel_formats::Result<Self> {
        let setup = crate::script::GameSetup::for_map_path(map, path, &rules.game_dir);
        Self::from_map_with(map, rules, setup)
    }

    /// New game with an explicit set-up (lobby: tribes, slots, difficulty,
    /// mode). Slots of type 2/3 become computer players.
    pub fn from_map_with(
        map: &MapFile,
        rules: Arc<Rules>,
        setup: crate::script::GameSetup,
    ) -> wusel_formats::Result<Self> {
        Self::new_game(map, rules, setup, true, &[])
    }

    /// `starts`: see [`Game::from_map_at`].
    pub(crate) fn new_game(
        map: &MapFile,
        rules: Arc<Rules>,
        setup: crate::script::GameSetup,
        ai_slots: bool,
        starts: &[Option<Pos>],
    ) -> wusel_formats::Result<Self> {
        let (tribes, united, dark_full) = (setup.tribes.clone(), setup.united, setup.dark_full);
        // who has chosen the Dark Tribe (a map that prescribes it means that of the campaigns)
        let played: Vec<crate::dark::DarkPlayer> = map
            .players()?
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let playable = p.tribe > 4 && tribes.get(i) == Some(&crate::military::DARK_TRIBE);
                crate::dark::DarkPlayer { playable, full: playable && dark_full, ..Default::default() }
            })
            .collect();
        let world = World::from_map(map)?;
        // (a damaged file may say anything)
        let on_map = |v: u32, size: i32| v.min(size.max(1) as u32 - 1) as i32;
        // (tribe and start; more players than the map has choose both)
        let start = |(x, y): (u32, u32)| Pos::new(on_map(x, world.w), on_map(y, world.h));
        let mut of_map: Vec<_> = map.players()?.iter().map(|p| (p.tribe, start(p.start))).collect();
        of_map.extend(starts.iter().skip(of_map.len()).map(|s| (u32::MAX, s.unwrap_or_default())));
        let players: Vec<PlayerState> = of_map
            .into_iter()
            .enumerate()
            .map(|(i, (tribe, start))| {
                let tribe = if tribe > 4 {
                    // (a map of the editor can ask for one of the engine's own)
                    let own = || u8::try_from(tribe).ok();
                    tribes.get(i).copied().or_else(own).filter(|&t| crate::folk::exists(t)).unwrap_or(0)
                } else {
                    tribe as u8
                };
                PlayerState {
                    tribe,
                    start,
                    transport: rules.transport_order[tribe as usize].clone(),
                    delivered: vec![0; 128],
                    min_carriers: 5,
                    want_diggers: 0,
                    want_builders: 0,
                    levelling_sites: 0,
                    want_special: vec![0; 5],
                    supply: crate::eco::default_supply(&rules, tribe),
                    tool_orders: vec![0; good::COUNT],
                    tool_rank: Vec::new(),
                    weapon_orders: vec![0; good::COUNT],
                    weapon_pct: crate::production::default_weapon_pct(tribe),
                    auto_weapons: true,
                    weapons_made: vec![0; good::COUNT],
                    beds: 0,
                    mana: 0,
                    mana_total: 0,
                    produced: vec![0; good::COUNT],
                    tally: Default::default(),
                    targets: vec![0; good::COUNT],
                    wanted: Vec::new(),
                }
            })
            .collect();
        let mut g = Game {
            tick: 0,
            rng: Rand16::new(Rand16::GAME_SEED),
            world,
            entities: Entities::default(),
            sched: Scheduler::default(),
            players,
            cursor: 0,
            requests: vec![Vec::new(); good::COUNT],
            tiling: None,
            old_ground: false,
            ahead: 0,
            steeper: 0,
            rules: Some(rules),
            script: crate::script::ScriptState::new(setup),
            mil: Default::default(),
            ai: Default::default(),
            animals: Default::default(),
            specialists: Default::default(),
            squads: Default::default(),
            spells: Default::default(),
            work_offset: (0, 0),
            notices: Vec::new(),
            happened: Vec::new(),
            culprit: 0,
            underway: None,
            stirs: Vec::new(),
            falls: Vec::new(),
            waits: Default::default(),
            prof: None,
            veh: Default::default(),
            dark: Default::default(),
            explore: None,
            tweaks: Tweaks { united_scripts: united, dark_full, ..Tweaks::default() },
            forbidden: Vec::new(),
            revealed: Vec::new(),
            guest_eyes: Vec::new(),
        };
        g.dark.players = played;
        g.rules = g.rules.take().map(|r| g.dark_rules(r));
        g.init_nature();
        let gone = crate::starts::Gone::new(&g, starts, map.players()?.len());
        gone.clear_land(&mut g.world);
        for b in map.buildings()?.iter().filter(|b| gone.left_out(b.player, Pos::new(b.x as i32, b.y as i32))) {
            g.clear_site(b.player, b.kind as u16, Pos::new(b.x as i32, b.y as i32));
        }
        // (the tiles come after the buildings: cut anew for each of them, a map with very many
        // players would take minutes to begin)
        for b in map.buildings()? {
            let at = Pos::new(b.x as i32, b.y as i32);
            if !gone.left_out(b.player, at) {
                g.place_finished_building(b.player, b.kind as u16, at);
            }
        }
        g.rebuild_tiling();
        for s in map.settlers()? {
            if gone.left_out(s.player, Pos::new(s.x as i32, s.y as i32)) {
                continue;
            }
            let mut kind = s.kind as u16;
            if g.dark_playable(s.player) {
                let Some(k) = Self::dark_people_of_map(kind) else { continue };
                kind = k;
            }
            if s.kind >= 200 {
                // vehicle type = value − 200
                let at = Pos::new(s.x as i32, s.y as i32);
                g.add_vehicle(s.player, (s.kind - 200) as u8, at, -1);
                continue;
            }
            if let Some(pos) = g.free_cell_near(Pos::new(s.x as i32, s.y as i32)) {
                g.spawn_settler(s.player, kind, pos);
            }
        }
        for p in map.piles()? {
            let pos = Pos::new(p.x as i32, p.y as i32);
            if g.world.inside(pos) && g.world.pile[g.world.idx(pos)] == 0 && !gone.left_out(0, pos) {
                g.create_pile(pos, p.good, p.amount.clamp(1, 8), PileRole::Storage, 0);
            }
        }
        if g.entities.iter().next().is_some() {
            g.rebuild_tiling();
        }
        g.init_military(map);
        g.init_dark();
        g.script_init_alliances();
        // run the script text (step 4), start resources of empty maps
        // (step 6), economy set-up (7), start script (8).
        g.script_load_map();
        let empty = map.chunk(wusel_formats::map::kind::SETTLERS).is_none()
            && map.chunk(wusel_formats::map::kind::BUILDINGS).is_none();
        for (p, start) in g.players.iter_mut().zip(starts) {
            p.start = start.unwrap_or(p.start);
        }
        g.script_start_resources(|i| empty || starts.get(i).is_some_and(|s| s.is_some()));
        g.start_dark_players();
        g.initial_specialists();
        g.initial_beds();
        g.begin_tally();
        // computer slots get an AI (type 2 → level 1, 3 → 2)
        if ai_slots {
            g.ai_init_from_setup();
        }
        g.script_start();
        Ok(g)
    }

    fn start_dark_players(&mut self) {
        for i in 0..self.players.len() {
            let slot = self.script.setup.slots.get(i).copied().unwrap_or(crate::script::Slot { team: 0, kind: 1 });
            let player = i as u8 + 1;
            if self.dark_playable(player) && slot.kind != 0 && !self.is_guest(player) {
                self.dark_start(player, slot.more_at_start());
            }
        }
    }

    /// At game start each player gets up to 5 diggers and 5 builders if
    /// tools are in stock.
    fn initial_specialists(&mut self) {
        use crate::ids::settler::{BUILDER, DIGGER};
        for pi in 0..self.players.len() {
            let player = pi as u8 + 1;
            let count = |g: &Game, t: u16| {
                g.entities
                    .of(player)
                    .filter(|e| {
                        e.owner == player && matches!(&e.kind, Kind::Settler(s) if s.stype == t)
                    })
                    .count() as i16
            };
            let stock = |g: &Game, good: u8| -> i16 {
                g.entities
                    .of(player)
                    .filter(|e| e.owner == player)
                    .filter_map(|e| match &e.kind {
                        Kind::Pile(p) if p.good == good => Some(p.amount as i16),
                        _ => None,
                    })
                    .sum()
            };
            let (diggers, builders) = (self.numbers().start_diggers as i16, self.numbers().start_builders as i16);
            let d = (diggers - count(self, DIGGER)).clamp(0, stock(self, good::SHOVEL));
            let b = (builders - count(self, BUILDER)).clamp(0, stock(self, good::HAMMER));
            self.players[pi].want_diggers = d;
            self.players[pi].want_builders = b;
        }
    }

    /// Wanted-conversion counter of a settler type (digger, builder, specialists 46..=50).
    pub fn want_mut(&mut self, player: u8, stype: u16) -> Option<&mut i16> {
        use crate::ids::settler::{BUILDER, DIGGER};
        let p = self.player_mut(player)?;
        match stype {
            DIGGER => Some(&mut p.want_diggers),
            BUILDER => Some(&mut p.want_builders),
            46..=50 => p.want_special.get_mut(stype as usize - 46),
            _ => None,
        }
    }

    /// Number of settlers of `stype` a player owns.
    pub fn count_settlers(&self, player: u8, stype: u16) -> usize {
        self.entities
            .of(player)
            .filter(|e| {
                e.alive
                    && e.owner == player
                    && matches!(&e.kind, Kind::Settler(s) if s.stype == stype)
            })
            .count()
    }

    /// Initial free beds: 10·⌈carriers/10⌉ + 10.
    fn initial_beds(&mut self) {
        let start = self.numbers().start_beds as u32;
        for pi in 0..self.players.len() {
            let c = self.count_settlers(pi as u8 + 1, crate::ids::settler::CARRIER) as u32;
            self.players[pi].beds += c.div_ceil(10) * 10 + start;
        }
    }

    /// Recompute caches that are not part of the saved state.
    /// Units one order reaches.
    pub fn max_group(&self) -> usize {
        if self.tweaks.big_selection { usize::MAX } else { MAX_GROUP }
    }

    pub fn rebuild_derived(&mut self, rules: Arc<Rules>) {
        self.rules = Some(self.dark_rules(rules));
        self.complete_shares();
        self.recall_kept();
        if std::mem::take(&mut self.old_ground) {
            self.repair_objects();
        }
        self.take_all_shores();
        self.rebuild_tiling();
        self.rebuild_animal_index();
    }

    pub fn rebuild_tiling(&mut self) {
        self.tiling = Some(Tiling::new(&self.world));
    }

    pub fn rules(&self) -> Arc<Rules> {
        self.rules.clone().expect("rules loaded")
    }

    pub fn tiling(&self) -> &Tiling {
        self.tiling.as_ref().expect("tiling built")
    }

    pub fn tribe_of(&self, player: u8) -> u8 {
        self.players
            .get(player.saturating_sub(1) as usize)
            .map_or(0, |p| p.tribe)
    }

    pub fn player_mut(&mut self, player: u8) -> Option<&mut PlayerState> {
        self.players.get_mut(player.saturating_sub(1) as usize)
    }

    pub fn eco_of(&self, p: Pos) -> u32 {
        if self.world.inside(p) {
            self.tiling().eco(&self.world, p)
        } else {
            0
        }
    }

    /// The place on a player's land that somebody means who looks at `p`: the cell itself, or if
    /// nobody can walk there (a building stands on it), or it is a little beyond the border, the nearest one. (The
    /// original counts the part of the land in the middle of the view up to about so many fields outside it.)
    pub fn ground_meant(&self, player: u8, p: Pos) -> Pos {
        const REACH: usize = 13;
        if self.world.owner_at(p) == player && self.eco_of(p) != 0 {
            return p;
        }
        let mut near = crate::grid::Spiral::get().up_to(REACH).iter().map(|s| p.offset(s.dx.into(), s.dy.into()));
        near.find(|&c| self.world.owner_at(c) == player && self.eco_of(c) != 0).unwrap_or(p)
    }

    /// Eco-sector an entity belongs to. Buildings use their door/flag cell
    /// (the hotspot itself becomes blocked).
    pub fn entity_eco(&self, id: Id) -> u32 {
        let Some(e) = self.entities.get(id) else {
            return 0;
        };
        if let Kind::Building(b) = &e.kind {
            if let Some(info) = self.building_info(e.tribe, b.btype) {
                let door = e.pos.offset(info.door.0, info.door.1);
                let flag = e.pos.offset(info.flag.0, info.flag.1);
                for c in [door, flag].into_iter().chain(
                    crate::grid::DIRS
                        .iter()
                        .map(|&(dx, dy)| door.offset(dx, dy)),
                ) {
                    let eco = self.eco_of(c);
                    if eco != 0 {
                        return eco;
                    }
                }
            }
        }
        self.eco_of(e.pos)
    }

    /// Where the middle of a building's working area comes to lie for a click at `at`:
    /// on the nearest land of an economy, which must be the building's own. (With `work.anywhere`
    /// just there.)
    pub fn work_center(&self, id: Id, at: Pos) -> Option<Pos> {
        let home = self.entities.building(id).and(self.entities.get(id))?.pos;
        if self.numbers().work_anywhere != 0 || self.dark_trains(id) {
            return self.world.inside(at).then_some(at);
        }
        let near = crate::grid::Spiral::get().up_to(4).iter().map(|e| at.offset(e.dx as i32, e.dy as i32));
        let c = near.into_iter().find(|&c| self.eco_of(c) != 0)?;
        (home.dist(c) < WORK_AREA_REACH && self.eco_of(c) == self.entity_eco(id)).then_some(c)
    }

    /// First free cell in spiral order around `p` (radius 15).
    pub fn free_cell_near(&self, p: Pos) -> Option<Pos> {
        crate::grid::Spiral::get()
            .up_to(15)
            .iter()
            .map(|e| p.offset(e.dx as i32, e.dy as i32))
            .find(|&c| self.world.inside(c) && self.world.free(c) && !(self.world.inside(p) && self.world.walled_off(p, c)))
    }

    pub fn spawn_settler(&mut self, player: u8, stype: u16, pos: Pos) -> Option<Id> {
        let tribe = self.tribe_of(player);
        let mut s = Settler::new(stype);
        s.from = pos;
        s.idle_since = self.tick;
        let id = self.entities.create(player, tribe, pos, Kind::Settler(s))?;
        let i = self.world.idx(pos);
        self.world.map_obj[i] = id;
        // enemy soldiers see specialists and donkeys at once
        if matches!(crate::military::warrior_type(stype), crate::military::wt::MISC | crate::military::wt::DONKEY) {
            if let Some(uid) = self.entities.get(id).map(|e| e.uid) {
                self.mil.others.insert(id, uid);
            }
        }
        // soldiers are awake at once
        let d = if crate::military::class_of(stype).is_some_and(|c| c != crate::military::Class::S && c != crate::military::Class::Sab) { 1 } else { 1 + self.rng.modulo(4) };
        self.sched.register(id, d);
        Some(id)
    }

    pub fn create_pile(
        &mut self,
        pos: Pos,
        good: u8,
        amount: u8,
        role: PileRole,
        building: Id,
    ) -> Option<Id> {
        let owner = self.world.owner_at(pos);
        let id = self.entities.create(
            owner,
            self.tribe_of(owner),
            pos,
            Kind::Pile(Pile {
                good,
                amount,
                leaving: 0,
                coming: 0,
                role,
                building,
            }),
        )?;
        let i = self.world.idx(pos);
        self.world.pile[i] = id;
        self.world.flags[i] |= flag::REPELLING;
        self.world.set_move_class(pos, cost::REPELLED);
        if matches!(
            role,
            PileRole::Production | PileRole::Anywhere | PileRole::Deliver
        ) {
            self.sched.register(id, crate::eco::PILE_TICKS);
        }
        Some(id)
    }

    /// The piles on these cells: the one the land knows of each, and those that share a cell with it.
    pub(crate) fn piles_on(&self, cells: &[Pos]) -> Vec<Id> {
        let known = cells.iter().map(|&c| self.world.pile[self.world.idx(c)]).filter(|&p| self.entities.pile(p).is_some());
        let more = |e: &&crate::entity::Entity| {
            e.alive && matches!(e.kind, Kind::Pile(_)) && self.world.pile[self.world.idx(e.pos)] != e.id && cells.contains(&e.pos)
        };
        known.chain(self.entities.iter().filter(more).map(|e| e.id)).collect()
    }

    pub fn remove_pile(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let pos = e.pos;
        let i = self.world.idx(pos);
        if self.world.pile[i] == id {
            let shares = |o: &&crate::entity::Entity| o.id != id && o.alive && o.pos == pos && matches!(o.kind, Kind::Pile(_));
            let other = self.entities.of(e.owner).find(shares).map_or(0, |o| o.id);
            self.world.pile[i] = other;
            if other == 0 {
                self.world.flags[i] &= !flag::REPELLING;
                self.world.set_move_class(pos, self.world.class_when_free(pos));
            }
        }
        if let Some(e) = self.entities.get_mut(id) {
            e.alive = false;
        }
        self.sched.bury(id);
    }

    pub fn apply(&mut self, issuer: u8, cmd: &Command) {
        if issuer != 0 && cmd.player(self) != Some(issuer) {
            return;
        }
        // (this goes also after the end)
        if let Command::Vanish { player } = *cmd {
            return self.vanish(player);
        }
        // whoever has lost gives no more orders
        if issuer != 0 && self.defeated(issuer) && !self.tweaks.beaten_command {
            return;
        }
        // orders come from other machines: a place may be anywhere
        let sane = -(1 << 14)..1 << 14;
        if cmd.place().is_some_and(|p| !self.world.inside(p) || !sane.contains(&p.x) || !sane.contains(&p.y)) {
            return;
        }
        if issuer != 0 && self.gave_up(issuer) {
            return;
        }
        let over;
        let cmd = match cmd.place().filter(|&p| issuer != 0 && self.beyond_axis(issuer, p)) {
            None => cmd,
            Some(at) => {
                let Some(rest) = self.goes_over(issuer, at, cmd) else { return };
                over = rest;
                &over
            }
        };
        match *cmd {
            Command::GiveUp { player } => self.give_up(player),
            Command::Fall { player } => self.fall(player),
            Command::Vanish { player } => self.vanish(player),
            Command::Wander { player, on } => {
                for id in self.entities.ids() {
                    let Some(e) = self.entities.get_mut(id) else {
                        continue;
                    };
                    if e.owner != player {
                        continue;
                    }
                    if let Kind::Settler(s) = &mut e.kind {
                        s.wander = on;
                        if !self.sched.is_registered(id) {
                            self.sched.register(id, 1);
                        }
                    }
                }
            }
            Command::Move { id, to } => {
                let spec = self
                    .entities
                    .settler(id)
                    .is_some_and(|s| crate::specialists::is_specialist(s.stype));
                if spec {
                    let owner = self.entities.get(id).map_or(0, |e| e.owner);
                    self.order_specialists(owner, &[id], to);
                } else if self.unit(id).is_some() {
                    let owner = self.entities.get(id).map_or(0, |e| e.owner);
                    self.apply_military(&Command::MoveUnits {
                        player: owner,
                        ids: vec![id],
                        to,
                        flags: 0,
                    });
                } else if self.entities.vehicle(id).is_some() {
                    let owner = self.entities.get(id).map_or(0, |e| e.owner);
                    self.apply_vehicle(&Command::MoveVehicles {
                        player: owner,
                        ids: vec![id],
                        to,
                    });
                } else if self.entities.settler(id).is_some() {
                    self.sent_on(id);
                    let s = self.entities.settler_mut(id).unwrap();
                    s.activity = Activity::GoTo { to, enter: false };
                    s.walker.go(to, crate::walk::wflag::CLOSE_ENOUGH);
                    self.heed(id);
                }
            }
            Command::Build { player, btype, at } => {
                self.place_site(player, btype, at);
            }
            Command::Demolish { id } => self.demolish_cmd(id),
            Command::SitePriority { id } => self.toggle_site_priority(id),
            Command::LevelOnly { id, on } => self.level_only(id, on),
            Command::FoundSettlement { id } => {
                let owner = self.entities.get(id).map_or(0, |e| e.owner);
                self.found_settlement(owner, id)
            }
            Command::MorphFoundationCart { id } => self.morph_foundation_cart(id),
            Command::SetWorking { id, on } => {
                self.started_by_hand(id, on);
                self.set_working(id, on);
            }
            Command::WantSpecialists {
                player,
                stype,
                delta,
            } => {
                if let Some(w) = self.want_mut(player, stype) {
                    *w = w.saturating_add(delta);
                }
            }
            Command::SetStorageAccept { id, good, on } => {
                if (good as usize) < good::COUNT && good != 0 {
                    if let Some(b) = self.entities.building_mut(id) {
                        if on {
                            b.accept |= 1 << good;
                        } else {
                            b.accept &= !(1 << good);
                        }
                    }
                    if !on {
                        let slot = |p: &Id| self.entities.pile(*p).is_some_and(|p| p.good == good);
                        let slots = self.entities.building(id).map_or(&[][..], |b| &b.piles[..]);
                        let slots: Vec<Id> = slots.iter().copied().filter(slot).collect();
                        self.carriers_let_go(&slots, false);
                    }
                }
            }
            Command::SetToolOrder {
                player,
                good,
                count,
            } => {
                let line = self.tweaks.tool_line;
                let Some(p) = self.player_mut(player) else { return };
                let Some(o) = p.tool_orders.get_mut(good as usize) else { return };
                let before = std::mem::replace(o, count.min(100));
                if line && !COUNTED.contains(&before) {
                    // (whoever comes back to the line is the last)
                    p.tool_rank.retain(|&g| g != good);
                    p.tool_rank.push(good);
                }
            }
            Command::MoveToolOrder { player, good, to } => {
                if let Some(p) = self.player_mut(player) {
                    p.tool_rank = p.tool_line();
                    move_priority(&mut p.tool_rank, good, to);
                }
            }
            Command::SetWeaponOrder {
                player,
                good,
                count,
            } => {
                if let Some(o) = self
                    .player_mut(player)
                    .and_then(|p| p.weapon_orders.get_mut(good as usize))
                {
                    *o = count.min(100);
                }
            }
            Command::SetWeaponPercent {
                player,
                good,
                percent,
            } => {
                if let Some(o) = self
                    .player_mut(player)
                    .and_then(|p| p.weapon_pct.get_mut(good as usize))
                {
                    *o = percent.min(100);
                }
            }
            Command::SetAutoWeapons { player, on } => {
                if let Some(p) = self.player_mut(player) {
                    p.auto_weapons = on;
                }
            }
            Command::SetSupplyWeight {
                player,
                btype,
                good,
                weight,
            } => {
                if let Some(p) = self.player_mut(player) {
                    p.supply.insert((btype, good), weight.min(100));
                }
            }
            Command::MoveTransportPriority { player, good, to } => {
                if let Some(p) = self.player_mut(player) {
                    move_priority(&mut p.transport, good, to);
                }
            }
            Command::SetMinCarriers { player, count } => {
                let carriers = self.count_settlers(player, crate::ids::settler::CARRIER);
                let most = usize::from(self.most_kept_carriers()).min(carriers).max(5) as u16;
                if let Some(p) = self.player_mut(player) {
                    p.min_carriers = count.clamp(5, most);
                }
            }
            Command::SetTarget { player, good, amount } => self.set_stock_target(player, good, amount),
            Command::SetWorkArea { id, at } => {
                let pos = self.entities.get(id).map(|e| e.pos);
                let anywhere = (self.numbers().work_anywhere != 0 || self.dark_trains(id)) && self.world.inside(at);
                if let (Some(pos), Some(b)) = (pos, self.entities.building_mut(id)) {
                    if anywhere || pos.dist(at) < WORK_AREA_REACH {
                        b.work_center = (at.x - pos.x, at.y - pos.y);
                        b.search = [(0, 0); 2];
                    }
                }
            }
            Command::MoveUnits {
                player,
                ref ids,
                to,
                flags,
            } => {
                // specialists in the selection get a specialist order
                let spec: Vec<Id> = ids
                    .iter()
                    .copied()
                    .filter(|&i| {
                        self.entities
                            .settler(i)
                            .is_some_and(|s| crate::specialists::is_specialist(s.stype))
                    })
                    .collect();
                if !spec.is_empty() {
                    self.order_specialists(player, &spec, to);
                    if flags & crate::orders::mv::FORCED != 0 {
                        self.only_walk(&spec);
                    }
                }
                self.apply_military(cmd);
            }
            Command::TowerCommand { .. }
            | Command::RecruitOrder { .. }
            | Command::SetGroup { .. }
            | Command::CastSpell { .. }
            | Command::SetAlliance { .. }
            | Command::SetFightingStrength { .. } => self.apply_military(cmd),
            Command::SetAi { player, level } => self.set_ai(player, level),
            Command::SteerAi { player, level, ref steer } => self.steer_ai(player, level, steer),
            Command::AiAttack { player, target, squads } => self.ai_attack_order(player, target, squads),
            Command::MoveSpecialists {
                player,
                ref ids,
                to,
            } => self.order_specialists(player, ids, to),
            Command::PioneerWay { player, ref ids, to } => self.order_way(player, ids, to),
            Command::Screen { player, news } => self.hear_screen(player, news),
            Command::WantHere { player, stype, delta, at } => self.want_here(player, stype, delta, at),
            Command::Probe { player, ref ids, to, room } => self.order_probe(player, ids, to, room),
            Command::DismissSpecialists { player, ref ids } => {
                self.dismiss_specialists(player, ids)
            }
            Command::WorkshopOrder { .. }
            | Command::MoveVehicles { .. }
            | Command::VehicleAttack { .. }
            | Command::StopVehicles { .. }
            | Command::SetVehicleAutoAmmo { .. }
            | Command::RequestAmmo { .. }
            | Command::DestroyVehicle { .. }
            | Command::BoardFerry { .. }
            | Command::UnloadFerry { .. }
            | Command::UnloadAt { .. }
            | Command::SetTradeTarget { .. }
            | Command::SetTradeOrder { .. }
            | Command::CallBack { .. }
            | Command::SendOff { .. } => self.apply_vehicle(cmd),
            Command::DarkTempleOrder { .. }
            | Command::DarkWork { .. }
            | Command::DarkRoam { .. }
            | Command::DarkUpgrade { .. }
            | Command::DarkLeave { .. }
            | Command::DarkBoard { .. }
            | Command::DarkFly { .. }
            | Command::DarkUnload { .. }
            | Command::DarkShamanCast { .. } => self.apply_dark(cmd),
        }
        self.tell_lesson(issuer, cmd);
    }

    /// Run one tick with the commands scheduled for it, as (issuer, command).
    pub fn step(&mut self, commands: &[(u8, Command)]) {
        let mut t = self.prof.is_some().then(std::time::Instant::now);
        let mut mark = |g: &mut Game, phase: usize| {
            if let (Some(t0), Some(p)) = (t.as_mut(), g.prof.as_mut()) {
                let now = std::time::Instant::now();
                p[phase] += now - *t0;
                *t0 = now;
            }
        };
        self.tick = self.tick.wrapping_add(1);
        self.ai.units_moved();
        self.notices.clear();
        self.happened.clear();
        self.stirs.clear();
        self.falls.clear();
        if self.tweaks.lasting_ground && self.world.kept.is_empty() {
            self.world.keep_ground();
        }
        self.wall_tick();
        for (p, c) in commands {
            self.apply(*p, c);
        }
        // commands issued by computer players in the previous tick
        if !self.ai.queue.is_empty() {
            for (p, c) in std::mem::take(&mut self.ai.queue) {
                self.apply(p, &c);
            }
        }
        mark(self, 0);
        self.military_tick();
        self.peace_tick();
        mark(self, 1);
        self.squads_tick();
        self.spells_tick();
        mark(self, 2);
        self.vehicles_tick();
        mark(self, 3);
        self.dark_tick();
        mark(self, 4);
        while let Some(id) = self.sched.pop() {
            self.update_entity(id);
        }
        for id in self.sched.finish_tick() {
            // (somebody else may get the number)
            self.leave_groups(id);
            self.entities.destroy(id);
        }
        mark(self, 5);
        if self.tick % 16 == 15 {
            self.economy_pass();
        }
        if self.tick % 32 == 0 {
            self.update_strikes();
        }
        mark(self, 6);
        self.specialists_tick();
        self.world_cursor();
        self.tally_tick();
        mark(self, 7);
        // step 2: computer players
        self.ai_update();
        self.ai.units_moved();
        mark(self, 8);
        // step 4 (after logic, AI and tiling).
        self.explore_update();
        self.script_update();
        mark(self, 9);
        // animals after the script update
        self.animals_tick();
        mark(self, 10);
    }

    /// Exploration tracking for `Game.IsAlmostAllLandExplored`.
    fn explore_update(&mut self) {
        if !self.script.land_explored_check {
            return;
        }
        let mut f = match self.explore.take() {
            Some(f) => f,
            None => Box::new(crate::fog::Fog::new(self, 1)),
        };
        f.allies_reveal = !self.script.allies_dont_reveal_fog;
        f.update(self);
        self.explore = Some(f);
    }

    /// World-time cursor: roads fade; fish migrate; one RNG draw per
    /// visited cell: geologist signs vanish with 7 %, ripe crops rot
    /// with 12 % per visit.
    fn world_cursor(&mut self) {
        let cells = self.world.cells() as u32;
        let rot = 12 * 65536 / 100;
        let sign = 7 * 65536 / 100;
        for _ in 0..(cells / 2000) {
            self.cursor = (self.cursor + 13) % cells;
            let i = self.cursor as usize;
            self.world.decrease_walk_count(i);
            self.migrate_fish(i);
            let r = self.rng.next();
            if self.world.deco[i] != 0 {
                if crate::specialists::is_sign(self.world.deco[i]) {
                    if r < sign && !self.tweaks.signs_stay {
                        self.remove_sign(i);
                    }
                } else if r < rot {
                    self.rot_crop(i);
                }
            }
        }
    }

    fn update_entity(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        if !e.alive {
            return;
        }
        if self.prof.is_some() && crate::path::STATS_ON.load(std::sync::atomic::Ordering::Relaxed) {
            let l = match &e.kind {
                Kind::Settler(s) => {
                    let a = format!("{:?}", s.activity);
                    let n = a.find(['(', ' ', '{']).unwrap_or(a.len());
                    format!("settler {} {}", s.stype, &a[..n])
                }
                Kind::Vehicle(_) => "vehicle".into(),
                _ => "other".into(),
            };
            crate::path::LABEL.with(|c| *c.borrow_mut() = l);
        }
        match e.kind {
            Kind::Settler(_) => self.update_settler(id),
            Kind::Building(_) => self.update_building(id),
            Kind::Pile(_) => self.update_pile(id),
            Kind::Deco(_) => self.update_deco(id),
            Kind::Vehicle(_) => self.update_vehicle(id),
        }
    }

    /// Deterministic state hash for desync detection.
    pub fn state_hash(&self) -> u64 {
        wusel_threads::fnv::of(self)
    }
}
