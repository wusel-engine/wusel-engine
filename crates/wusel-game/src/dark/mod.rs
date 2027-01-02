//! The Dark Tribe (tribe 3):,.
//!
//! * `land.rs`: the dark-land layer (world flag 0x04 + landscape bit 0x40),
//!   conversion green ↔ dark, Dark Tribe placement, buildings collapsing
//!   when the land around them turns green.
//! * `buildings.rs`: dark temple / fortress (unit production for mana, the
//!   temple's strike), mushroom farm (its farmer), manakopter hall.
//! * `units.rs`: dark gardeners (green → dark), mushroom farmers, slaves
//!   (the other tribes' gardeners are specialists.rs; their work calls
//!   `gardener_heals` → `turn_green`).
//! * `shaman.rs`: shamans (enslave, rot, teleport).
//! * `kopter.rs`: the manakopter (flying transport).
//! * `full.rs`: the tribe as people and computers play it, with the temple it
//!   must not lose. `set.rs`: its buildings.
//! * `play.rs`: what `full.rs` goes by, too, and the rules from before it, with
//!   towers and a slave camp, for the matches that began with them. Everything
//!   else is the Dark Tribe of the campaigns.
//!
//! All state lives in [`DarkState`] (`Game::dark`).

mod ai;
mod buildings;
pub mod full;
mod kopter;
mod lift;
pub(crate) mod land;
pub mod play;
pub(crate) mod script;
pub mod set;
mod shaman;
mod units;

use crate::entity::{Activity, Id, Kind};
use crate::game::{Command, Game};
use crate::grid::Pos;
use crate::military::DARK_TRIBE;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Settler types.
pub const SWORDSMAN: u16 = 29;
pub const BOWMAN: u16 = 32;
pub const GARDENER: u16 = 50;
pub const DARK_GARDENER: u16 = 52;
pub const MUSHROOM_FARMER: u16 = 53;
pub const SHAMAN: u16 = 54;
pub const SLAVE: u16 = 55;
/// Pseudo settler type of the manakopter entity (not in the game's tables;
/// like the tower door's type 69).
pub const MANAKOPTER: u16 = 70;

/// Dark Tribe building types.
pub mod bt {
    pub const MUSHROOM_FARM: u16 = 49;
    pub const DARK_TEMPLE: u16 = 50;
    pub const FORTRESS: u16 = 51;
    pub const KOPTER_HALL: u16 = 80;
}

/// The temple's six order slots (round robin): swordsman, bowman, shaman,
/// dark gardener, mushroom farmer; slot 5 is unused.
pub const ORDER_SLOTS: [u16; 6] = [SWORDSMAN, BOWMAN, SHAMAN, DARK_GARDENER, MUSHROOM_FARMER, 0];
/// Order count meaning "produce continuously".
pub const ENDLESS: u8 = 100;

/// Settlers that look for work on their own when idle (Dark Tribe
/// workers, slaves). The other tribes' gardeners work on orders
/// (specialists.rs) and call `gardener_heals`.
pub fn autonomous(stype: u16) -> bool {
    matches!(stype, DARK_GARDENER | MUSHROOM_FARMER | SLAVE)
}

/// Settlers that walk anywhere (the Dark Tribe owns no territory; gardeners
/// work on unowned dark land).
pub fn walks_freely(stype: u16) -> bool {
    stype == GARDENER || autonomous(stype)
}

/// So far around a dark temple or fortress its own player sees, and whoever it strikes.
pub(crate) const TEMPLE_SEEN: i32 = 25;

/// Dark temple or fortress of the Dark Tribe.
pub fn is_dark_temple(tribe: u8, btype: u16) -> bool {
    tribe == DARK_TRIBE && matches!(btype, bt::DARK_TEMPLE | bt::FORTRESS)
}

/// Dark Tribe building handled by this module.
pub fn is_dark_building(tribe: u8, btype: u16) -> bool {
    tribe == DARK_TRIBE
        && matches!(
            btype,
            bt::MUSHROOM_FARM | bt::DARK_TEMPLE | bt::FORTRESS | bt::KOPTER_HALL
        )
}

/// `id` is a manakopter entity.
pub fn is_kopter(g: &Game, id: Id) -> bool {
    g.entities
        .settler(id)
        .is_some_and(|s| s.stype == MANAKOPTER)
}

/// Per-player Dark Tribe state.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DarkPlayer {
    /// Temple orders per slot (`ORDER_SLOTS`), 100 = endless.
    pub orders: [u8; 6],
    /// Next slot of the round robin.
    pub next_slot: u8,
    /// AI behaviour switches set by scripts (`AI.DarkTribeUse…`); stored
    /// here for the AI, `true` = default.
    pub no_shamans: bool,
    pub no_gardeners: bool,
    pub ignore_fighters: bool,
    /// Statistics: mushroom farms this player destroyed, servants freed by
    /// this player, units produced by its temples.
    pub farms_destroyed: u32,
    pub servants_freed: u32,
    pub produced: u32,
    pub mana_spheres: u32,
    /// "The current manacopter" of `DarkTribe.AddManakopter`.
    pub kopter: Id,
    /// Where it had manakopter halls, and when it lost the last one.
    pub halls: Vec<Pos>,
    pub hall_lost: u32,
    /// Chosen in the lobby: plays with the rules of `play.rs`.
    pub playable: bool,
    /// Own dark land in cells, counted every ten seconds.
    pub land: u32,
    /// Plays with the rules of `full.rs` instead (then `playable`, too).
    pub full: bool,
    /// What its swordsmen and its bowmen have learned: 0 for level 1, up to 2.
    pub levels: [u8; 2],
}

/// State of a gardener / Dark Tribe worker / slave (`Activity::Dark`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    /// Look for work at the next update.
    Search,
    /// Walking to `target` to convert land there.
    GoConvert,
    /// Converting land at `target` until `until`.
    Convert,
    /// Mushroom farmer: inside his farm (`building`).
    Inside,
    GoPlant,
    Plant,
    /// (Only in old saves: the farm itself takes the ripe mushrooms.)
    GoHarvest,
    Harvest,
    /// Carrying a mana sphere to the temple `building2`; he does not come back.
    GoTemple,
    /// Walking home to the farm's door.
    GoHome,
    /// Slave: walking to a spot near his farm / polishing there.
    GoFarm,
    Polish,
    /// Dark gardener: on his way to the place he was sent to.
    GoPlace,
    /// Gardener and slave of `full.rs`: on the way to `goal`, where the manakopter `building2` docks for
    /// him, or there already.
    Boards,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Worker {
    pub uid: u32,
    pub task: Task,
    pub target: Pos,
    /// Home farm (farmer, slave).
    pub building: Id,
    /// Temple a sphere is carried to.
    pub building2: Id,
    pub until: u32,
    /// `target` carries a work reservation (world flag 0x20) of ours.
    pub reserved: bool,
    /// Walking failures in a row.
    pub fails: u8,
    /// Dark gardener: the place he was sent to, he works near it (0, 0: where he is).
    pub goal: Pos,
    /// Farmer with a sphere: its mana, if somebody plays the tribe (`play.rs`).
    pub mana: u32,
    /// Dark gardener of `full.rs`: he stays in the circle around `goal`.
    pub stay: bool,
}

impl Worker {
    fn new(uid: u32, task: Task) -> Self {
        Worker {
            uid,
            task,
            target: Pos::default(),
            building: 0,
            building2: 0,
            until: 0,
            reserved: false,
            fails: 0,
            goal: Pos::default(),
            mana: 0,
            stay: false,
        }
    }
}

/// What a mushroom farm does while its farmer plants: ripe mushrooms around it dissolve into
/// spores that fly to it, and there a sphere of mana grows.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Farm {
    pub uid: u32,
    /// Mushrooms in the sphere so far, up to [`SPHERE`].
    pub sphere: u8,
    pub phase: FarmPhase,
    /// Since when and until when it is in this phase.
    pub since: u32,
    pub until: u32,
    /// When it took its last mushroom.
    pub last: u32,
    /// Where in its area it goes on looking for ripe mushrooms and for places to plant.
    pub ripe: u16,
    pub seed: u16,
    /// The farm of `full.rs`: what its slaves have made and nobody has fetched, in
    /// `full::PART`ths of a point.
    pub mana: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FarmPhase {
    #[default]
    Rest,
    /// Open for the spores on their way.
    Open,
    /// They flow into the sphere.
    Flow,
}

/// Mushrooms that make a sphere of mana.
pub const SPHERE: u8 = 8;

/// Spell a shaman is casting or ordered to cast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShamanSpell {
    Enslave,
    Rot,
    Teleport,
}

impl ShamanSpell {
    /// By its number in [`Command::DarkShamanCast`].
    pub fn of(spell: u8) -> ShamanSpell {
        match spell {
            2 => ShamanSpell::Rot,
            7 => ShamanSpell::Teleport,
            _ => ShamanSpell::Enslave,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shaman {
    pub uid: u32,
    /// Own mana pool (`DTShamanManaPool`), refilled on dark land.
    pub mana: i32,
    pub next_full: u32,
    /// Cast in progress: effect at `cast_until`.
    pub cast: Option<(ShamanSpell, Id, u32, Pos)>,
    pub cast_until: u32,
    /// Civilian being chased (id, uid).
    pub chase: Option<(Id, u32)>,
    /// Player/AI order: cast `spell` at a cell.
    pub order: Option<(ShamanSpell, Pos)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Kopter {
    pub uid: u32,
    /// Hall that built it (0 = script).
    pub hall: Id,
    pub passengers: Vec<Id>,
    /// Units walking to board: (id, uid).
    pub boarding: Vec<(Id, u32)>,
    pub dest: Option<Pos>,
    pub landed: bool,
    /// It lets everybody out where it is flying to (`lift.rs`).
    pub unload: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Hall {
    pub uid: u32,
    /// Stock for the next manakopter (filled by shamans' teleport spell).
    pub boards: u8,
    pub iron: u8,
    pub kopter: Id,
    pub kopter_uid: u32,
    /// A computer player's hall: it has seen its first stock, mana it gathered itself, what is
    /// still to be put into the manakopter it makes, and when the next piece is.
    pub begun: bool,
    pub mana: u32,
    pub making: u32,
    pub next: u32,
}

/// A delayed Dark Tribe effect.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pending {
    pub at: u32,
    /// Civilian to enslave (id, uid) for player `by`.
    pub target: Id,
    pub uid: u32,
    pub by: u8,
}

/// Cosmetic events for the client; cleared every tick, not saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DarkEvent {
    /// Land changed (also AI event 29).
    Land { at: Pos, dark: bool },
    /// A shaman cast (spell 0 enslave, 2 rot, 7 teleport).
    Spell { shaman: Id, spell: u8, at: Pos },
    /// A civilian became a slave.
    Enslaved { at: Pos, by: u8 },
    /// The temple strikes a unit (damage lands later).
    Strike { from: Pos, to: Pos },
    /// A Dark Tribe building collapsed (land turned green around it).
    Collapsed {
        building: Id,
        btype: u16,
        at: Pos,
        by: u8,
    },
    /// A mana sphere arrived at a temple.
    Mana { player: u8, at: Pos },
    /// A mushroom dissolves (`grow` ticks), its spores fly to a farm and are there at `until`.
    Spores { from: Pos, to: Pos, grow: u32, until: u32 },
    /// A temple produced a unit.
    Produced { player: u8, stype: u16, at: Pos },
    /// A manakopter was destroyed.
    KopterDestroyed { at: Pos },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DarkState {
    pub players: Vec<DarkPlayer>,
    /// Settlers with `Activity::Dark` (except manakopters).
    pub workers: BTreeMap<Id, Worker>,
    pub shamans: BTreeMap<Id, Shaman>,
    pub kopters: BTreeMap<Id, Kopter>,
    pub halls: BTreeMap<Id, Hall>,
    pub farms: BTreeMap<Id, Farm>,
    /// Dark Tribe buildings (id → uid), for the collapse rule.
    pub buildings: BTreeMap<Id, u32>,
    pub pending: Vec<Pending>,
    /// "The current manacopter" of the `DarkTribe` script functions.
    pub current_kopter: Id,
    /// Buildings of players with the rules of `play.rs`.
    pub works: BTreeMap<Id, play::Work>,
    #[serde(skip)]
    pub events: Vec<DarkEvent>,
}

impl Game {
    /// Per-player Dark Tribe state (created on demand).
    pub fn dark_player(&mut self, player: u8) -> Option<&mut DarkPlayer> {
        let n = self.players.len();
        if self.dark.players.len() < n {
            self.dark.players.resize_with(n, Default::default);
        }
        self.dark.players.get_mut(player.wrapping_sub(1) as usize)
    }

    pub fn dark_player_ref(&self, player: u8) -> Option<&DarkPlayer> {
        self.dark.players.get(player.wrapping_sub(1) as usize)
    }

    /// Game start: Dark Tribe records for the map's buildings.
    pub fn init_dark(&mut self) {
        let n = self.players.len();
        self.dark.players.resize_with(n, Default::default);
        let ids: Vec<Id> = self
            .entities
            .iter()
            .filter(|e| matches!(&e.kind, Kind::Building(b) if is_dark_building(e.tribe, b.btype)))
            .map(|e| e.id)
            .collect();
        for id in ids {
            self.register_dark_building(id);
        }
    }

    /// `[AI]` value of Balancing.cfg or the engine default.
    pub fn ai_cfg(&self, name: &str, default: i32) -> i32 {
        self.rules().config.int("AI", name, default)
    }

    /// Per-tick Dark Tribe work, after the military tick.
    pub fn dark_tick(&mut self) {
        self.dark.events.clear();
        if self.dark.players.len() < self.players.len() {
            let n = self.players.len();
            self.dark.players.resize_with(n, Default::default);
        }
        if !self.dark.pending.is_empty() {
            self.run_dark_pending();
        }
        self.dark_ai_tick();
        self.dark_play_tick();
        if self.tick % 64 == 41 {
            self.cleanup_dark();
        }
    }

    /// Drop records of entities that no longer exist (releasing their work
    /// reservations).
    fn cleanup_dark(&mut self) {
        let ents = &self.entities;
        let alive = |id: Id, uid: u32| ents.get(id).is_some_and(|e| e.alive && e.uid == uid);
        let dead: Vec<(Id, Pos, bool)> = self
            .dark
            .workers
            .iter()
            .filter(|(id, w)| {
                !alive(**id, w.uid)
                    || !self
                        .entities
                        .settler(**id)
                        .is_some_and(|s| s.activity == Activity::Dark)
            })
            .map(|(&id, w)| (id, w.target, w.reserved))
            .collect();
        for (id, t, reserved) in dead {
            if reserved {
                self.release_cell(t);
            }
            self.dark.workers.remove(&id);
        }
        let ents = &self.entities;
        let alive = |id: Id, uid: u32| ents.get(id).is_some_and(|e| e.alive && e.uid == uid);
        self.dark.shamans.retain(|&id, s| alive(id, s.uid));
        self.dark.halls.retain(|&id, h| alive(id, h.uid));
        self.dark.farms.retain(|&id, f| alive(id, f.uid));
        self.dark.buildings.retain(|&id, &mut uid| alive(id, uid));
        let gone: Vec<Id> = self
            .dark
            .kopters
            .iter()
            .filter(|(id, k)| !alive(**id, k.uid))
            .map(|(&id, _)| id)
            .collect();
        for id in gone {
            self.dark.kopters.remove(&id);
        }
    }

    pub(crate) fn release_cell(&mut self, p: Pos) {
        if self.world.inside(p) {
            let i = self.world.idx(p);
            self.world.flags[i] &= !crate::world::flag::WORK;
        }
    }

    /// Commands of the Dark Tribe (game.rs `Command::Dark*`).
    pub fn apply_dark(&mut self, cmd: &Command) {
        match cmd {
            &Command::DarkTempleOrder {
                player,
                slot,
                count,
            } => {
                if (slot as usize) < 5 {
                    if let Some(p) = self.dark_player(player) {
                        p.orders[slot as usize] = count.min(ENDLESS);
                    }
                }
            }
            Command::DarkWork { player, ids, at } => {
                for &id in ids {
                    self.dark_send_to_work(*player, id, *at);
                }
            }
            Command::DarkRoam { player, ids } => self.dark_roam(*player, ids),
            &Command::DarkUpgrade { player, slot } => self.dark_upgrade(player, slot.into()),
            Command::DarkBoard {
                player,
                kopter,
                ids,
            } => {
                if self.dark_full(*player) {
                    self.kopter_fetches(*player, *kopter, ids);
                } else {
                    self.kopter_board(*player, *kopter, ids);
                }
            }
            &Command::DarkFly { kopter, to } => {
                if self.entities.get(kopter).is_some_and(|e| self.dark_full(e.owner)) {
                    self.kopter_goes(kopter, to);
                } else {
                    self.kopter_fly(kopter, to);
                }
            }
            &Command::DarkLeave { kopter, id } => self.kopter_lets_out(kopter, id),
            &Command::DarkUnload { kopter } => self.kopter_unload(kopter),
            &Command::DarkShamanCast { shaman, spell, at } => {
                self.shaman_order(shaman, ShamanSpell::of(spell), at);
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ queries

    /// Mushroom farms of a player (finished, standing).
    pub fn mushroom_farms(&self, player: u8) -> usize {
        self.dark_buildings_of(player, &[bt::MUSHROOM_FARM]).len()
    }

    /// The player's Dark Tribe buildings of the given types, in id order.
    pub fn dark_buildings_of(&self, player: u8, types: &[u16]) -> Vec<Id> {
        self.dark
            .buildings
            .iter()
            .filter_map(|(&id, &uid)| {
                let e = self.entities.get(id)?;
                let b = self.entities.building(id)?;
                (e.alive
                    && e.uid == uid
                    && e.owner == player
                    && b.site.is_none()
                    && types.contains(&b.btype))
                .then_some(id)
            })
            .collect()
    }

    /// Statistic: mushroom farms destroyed by `player`.
    pub fn farms_destroyed(&self, player: u8) -> u32 {
        self.dark_player_ref(player)
            .map_or(0, |p| p.farms_destroyed)
    }

    /// Statistic: servants freed by `player`.
    pub fn servants_freed(&self, player: u8) -> u32 {
        self.dark_player_ref(player).map_or(0, |p| p.servants_freed)
    }

    /// Mana a mushroom farmer's sphere brings: `DTManaPerSphere` of the
    /// player's difficulty level (script variable if set, else the engine
    /// default 2/6/8).
    pub fn mana_per_sphere(&self, player: u8) -> u32 {
        self.ai_var(player, "DTManaPerSphere", [2, 6, 8])
            .clamp(0, 1000) as u32
    }

    /// Mana cost of a temple unit (`[AI]` `DTCost…`).
    pub fn dark_unit_cost(&self, stype: u16) -> u32 {
        let (name, d) = match stype {
            SWORDSMAN => ("DTCostSwordman", 15),
            BOWMAN => ("DTCostBowman", 15),
            DARK_GARDENER => ("DTCostDarkGardener", 5),
            MUSHROOM_FARMER => ("DTCostMushroomFarmer", 5),
            SHAMAN => ("DTCostShaman", 10),
            _ => return u32::MAX,
        };
        self.ai_cfg(name, d).max(0) as u32
    }

    /// Script `AI.DarkTribeUse…` switches.
    pub fn dark_set_flag(&mut self, player: u8, flag: u8, on: bool) {
        if let Some(p) = self.dark_player(player) {
            match flag {
                0 => p.no_shamans = !on,
                1 => p.no_gardeners = !on,
                _ => p.ignore_fighters = on,
            }
        }
    }
}
