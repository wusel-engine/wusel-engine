//! Military core: unit tables, the per-player military state,
//! fighting strength, the influence gate, damage and death, defeat and
//! victory.
//!
//! Everything military lives in [`Military`] (one field of `Game`), keyed
//! by entity id with the entity's unique id to detect id reuse. Soldiers
//! under military control carry `Activity::Military`; their behaviour is in
//! `combat.rs`, military buildings in `tower.rs`, territory in
//! `territory.rs`, recruitment in `barracks.rs`, spells in `magic.rs`.

use crate::ai::grudge;
use crate::entity::{Activity, Entity, Id, Kind, Settler};
use crate::game::Game;
use crate::grid::Pos;
use crate::happened::Happened;
use crate::notices::Notice;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use wusel_players::Handicap;
use wusel_threads::pieces::Pieces;

/// Warrior types.
pub mod wt {
    pub const NONE: u8 = 0;
    pub const DARK_WORKER: u8 = 1;
    pub const SWORD: u8 = 2;
    pub const BOW: u8 = 3;
    pub const SPECIAL: u8 = 4;
    pub const LEADER: u8 = 5;
    pub const PRIEST: u8 = 6;
    pub const MISC: u8 = 7;
    pub const MIL_BUILDING: u8 = 12;
    pub const DOOR: u8 = 13;
    pub const DONKEY: u8 = 14;
}

/// Settler type of the invisible door pseudo-settler.
pub const DOOR_TYPE: u16 = 69;
pub const PRIEST: u16 = 45;
pub const SQUAD_LEADER: u16 = 44;
pub const DARK_TRIBE: u8 = 3;

/// Military building types.
pub mod bt {
    pub const BARRACKS: u16 = 24;
    pub const LOOKOUT: u16 = 45;
    pub const SMALL_TOWER: u16 = 46;
    pub const BIG_TOWER: u16 = 47;
    pub const CASTLE: u16 = 48;
    pub const EYECATCHER_FIRST: u16 = 64;
    pub const EYECATCHER_LAST: u16 = 75;

    pub fn is_tower(b: u16) -> bool {
        (SMALL_TOWER..=CASTLE).contains(&b)
    }
}

/// All the health a building of this type can have.
pub(crate) fn full_health(info: &wusel_formats::gamedata::BuildingInfo) -> i32 {
    if bt::is_tower(info.id as u16) { info.hitpoints / 4 } else { info.hitpoints }
}

/// Warrior type of a settler type (release table).
pub fn warrior_type(stype: u16) -> u8 {
    match stype {
        53 | 55 => wt::DARK_WORKER,
        29..=31 => wt::SWORD,
        32..=34 => wt::BOW,
        35..=43 | 61..=63 | 54 => wt::SPECIAL,
        44 => wt::LEADER,
        45 => wt::PRIEST,
        46..=50 | 52 => wt::MISC,
        60 => wt::DONKEY,
        // the special soldiers of the engine's own tribes
        71..=82 => wt::SPECIAL,
        DOOR_TYPE => wt::DOOR,
        _ => wt::NONE,
    }
}

/// Level 1..3 (squad leader 4).
pub fn level(stype: u16) -> u8 {
    match stype {
        30 | 33 | 36 | 39 | 42 | 62 => 2,
        31 | 34 | 37 | 40 | 43 | 63 => 3,
        44 => 4,
        71..=82 => ((stype - 71) % 3) as u8 + 1,
        _ => 1,
    }
}

/// Settlers that are under military control (soldiers, specials, squad
/// leaders, priests).
pub fn is_unit(stype: u16) -> bool {
    matches!(warrior_type(stype), 2..=6)
}

/// Behaviour classes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    Sw,
    Bo,
    SL,
    M,
    A,
    B,
    C,
    S,
    Sab,
}

pub fn class_of(stype: u16) -> Option<Class> {
    Some(match stype {
        29..=31 => Class::Sw,
        32..=34 => Class::Bo,
        44 => Class::SL,
        35..=37 => Class::M,
        38..=40 => Class::A,
        41..=43 => Class::B,
        61..=63 => Class::C,
        54 => Class::S,
        46 => Class::Sab,
        71..=73 | 77..=79 => Class::B,
        74..=76 => Class::C,
        80..=82 => Class::M,
        _ => return None,
    })
}

/// Missile kinds: what flies and how it is drawn.
pub mod missile {
    pub const ARROW: u8 = 0;
    pub const DART: u8 = 1;
    pub const STONE_ROMAN: u8 = 2;
    pub const STONE_VIKING: u8 = 3;
    pub const STONE_MAYA: u8 = 4;
    pub const TOWER_STONE: u8 = 5;
    pub const THORSHAMMER: u8 = 6;
    pub const SLIME: u8 = 7;
    pub const SMALL_STONE: u8 = 8;
    pub const BIG_STONE: u8 = 9;
    pub const BULLET: u8 = 10;

    /// Missile of a ranged soldier of settler type `stype`.
    pub fn of_soldier(stype: u16, tribe: u8) -> u8 {
        match stype {
            // (a net flies like a dart; it is drawn as one where nobody has our picture of it)
            41..=43 | 77..=79 => DART,
            61 | 62 => SMALL_STONE,
            63 => BIG_STONE,
            71..=73 => SMALL_STONE,
            _ if tribe == super::DARK_TRIBE => SLIME,
            _ => ARROW,
        }
    }

    /// Missile of a war machine or warship.
    pub fn of_vehicle(warship: bool, tribe: u8) -> u8 {
        match (crate::folk::kin(tribe), warship) {
            (1, false) => THORSHAMMER,
            (1, true) => STONE_VIKING,
            (2, _) => STONE_MAYA,
            (4, _) => BULLET,
            _ => STONE_ROMAN,
        }
    }
}

/// Target flags.
pub mod tf {
    pub const MELEE: u8 = 1;
    pub const RANGED: u8 = 2;
    pub const VISIBLE: u8 = 4;
    pub const INVISIBLE: u8 = 8;
}

pub struct ClassProps {
    pub requires: u8,
    /// Bit `wt` set = warrior type excluded.
    pub excluded: u16,
    /// Priority per target warrior type 0..14.
    pub prio: [u8; 15],
}

const fn bits(list: &[u8]) -> u16 {
    let mut m = 0u16;
    let mut i = 0;
    while i < list.len() {
        m |= 1 << list[i];
        i += 1;
    }
    m
}

const P_SW: [u8; 15] = [0, 0, 6, 6, 5, 4, 5, 2, 3, 3, 0, 0, 0, 6, 1];
const P_BO: [u8; 15] = [0, 0, 6, 6, 5, 4, 5, 2, 3, 3, 0, 0, 6, 0, 1];
const P_SL: [u8; 15] = [0, 0, 6, 6, 5, 4, 5, 2, 3, 3, 0, 0, 0, 0, 1];
const P_M: [u8; 15] = [0, 0, 6, 6, 5, 4, 5, 2, 0, 0, 0, 0, 0, 6, 1];
const P_BC: [u8; 15] = [0, 0, 6, 6, 5, 4, 5, 2, 0, 0, 0, 0, 0, 0, 1];
const P_CIV: [u8; 15] = [8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

pub fn props(c: Class) -> ClassProps {
    use tf::*;
    match c {
        Class::Sw => ClassProps {
            requires: MELEE,
            excluded: bits(&[0, 1, 10, 11, 12]),
            prio: P_SW,
        },
        Class::Bo => ClassProps {
            requires: RANGED,
            excluded: bits(&[0, 1, 12, 13]),
            prio: P_BO,
        },
        Class::SL => ClassProps {
            requires: MELEE,
            excluded: bits(&[0, 1, 10, 11, 12, 13]),
            prio: P_SL,
        },
        Class::M => ClassProps {
            requires: MELEE | VISIBLE,
            excluded: bits(&[0, 1, 8, 9, 10, 11, 12, 13]),
            prio: P_M,
        },
        Class::A => ClassProps {
            requires: MELEE,
            excluded: bits(&[0, 1, 10, 11, 12, 13]),
            prio: P_SW,
        },
        Class::B => ClassProps {
            requires: RANGED | VISIBLE,
            excluded: bits(&[0, 1, 8, 9, 10, 11, 12, 13]),
            prio: P_BC,
        },
        Class::C => ClassProps {
            requires: RANGED | VISIBLE,
            excluded: bits(&[0, 1, 8, 9, 10, 11, 12, 13]),
            prio: P_BC,
        },
        Class::S | Class::Sab => ClassProps {
            requires: VISIBLE,
            excluded: !1u16,
            prio: P_CIV,
        },
    }
}

/// Frames of a shot with the bow where all tribes shoot equally fast: as many as most archers have
/// pictures of it (the Mayas have 21, the Dark Tribe 19).
const SHOT: u32 = 20;

/// Fight animation job part name of a unit type.
pub fn fight_part(stype: u16, heal: bool) -> &'static str {
    match crate::folk::moves_like(stype) {
        29 => "SML01_FIGHT",
        30 => "SML02_FIGHT",
        31 => "SML03_FIGHT",
        32 => "BML01_SHOOT",
        33 => "BML02_SHOOT",
        34 => "BML03_SHOOT",
        35 if heal => "MEL01_HEAL",
        36 if heal => "MEL02_HEAL",
        37 if heal => "MEL03_HEAL",
        35 => "MEL01_FIGHT",
        36 => "MEL02_FIGHT",
        37 => "MEL03_FIGHT",
        38 => "AWL01_FIGHT",
        39 => "AWL02_FIGHT",
        40 => "AWL03_FIGHT",
        41 => "BGWL01_FIGHT",
        42 => "BGWL02_FIGHT",
        43 => "BGWL03_FIGHT",
        44 => "SQL_FIGHT",
        61 => "BCL01_FIGHT",
        62 => "BCL02_FIGHT",
        63 => "BCL03_FIGHT",
        45 => "PR_CASTSPELL",
        _ => "SML01_FIGHT",
    }
}

/// Unit orders / states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// Stand, fight what comes into range.
    Idle,
    /// Walk to the destination, fight on the way.
    AttackMove,
    /// Walk only.
    Forced,
    /// Hold: only attack targets already in range.
    Guard,
}

/// A carrier on its way to become a soldier.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecruitJob {
    pub barracks: Id,
    pub stype: u16,
    /// Reserved goods: (pile, amount).
    pub goods: Vec<(Id, u8)>,
}

/// A priest ordered to cast a spell.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpellJob {
    pub spell: u8,
    pub at: Pos,
    /// Tick the effect executes (0 = still walking / not cast).
    pub effect_at: u32,
}

/// Per-unit military state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Unit {
    pub uid: u32,
    pub mode: Mode,
    pub dest: Option<Pos>,
    /// Appended destinations (shift-click).
    pub queue: VecDeque<Pos>,
    /// Patrol: the other end of the patrol route.
    pub patrol: Option<Pos>,
    pub target: Id,
    pub target_uid: u32,
    pub chasing: bool,
    pub next_full: u32,
    /// Attack in progress: hit resolves at `attack_until`.
    pub attack_until: u32,
    pub attack_target: Id,
    pub attack_uid: u32,
    pub attack_heal: bool,
    /// Military building this unit is ordered to / sits in (0 = free).
    pub building: Id,
    pub inside: bool,
    /// Tower guard standing in the door.
    pub guard: bool,
    /// Squad-leader bonus flag.
    pub squad: bool,
    pub heal_charges: u8,
    pub heal_regen: u32,
    pub frozen_until: u32,
    pub frightened_until: u32,
    pub shield_until: u32,
    pub bloodlust_until: u32,
    pub invisible_until: u32,
    /// A bowman without arrows.
    pub no_arrows_until: u32,
    pub recruit: Option<RecruitJob>,
    pub spell: Option<SpellJob>,
}

impl Unit {
    pub fn new(uid: u32) -> Self {
        Unit {
            uid,
            mode: Mode::Idle,
            dest: None,
            queue: VecDeque::new(),
            patrol: None,
            target: 0,
            target_uid: 0,
            chasing: false,
            next_full: 0,
            attack_until: 0,
            attack_target: 0,
            attack_uid: 0,
            attack_heal: false,
            building: 0,
            inside: false,
            guard: false,
            squad: false,
            heal_charges: 1,
            heal_regen: 0,
            frozen_until: 0,
            frightened_until: 0,
            shield_until: 0,
            bloodlust_until: 0,
            invisible_until: 0,
            no_arrows_until: 0,
            recruit: None,
            spell: None,
        }
    }

    /// Free (selectable): not attached to a building, not recruiting.
    pub fn free(&self) -> bool {
        self.building == 0 && !self.inside && !self.guard && self.recruit.is_none()
    }
}

/// Building menu commands of a military building.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TowerOp {
    /// Wish +1 for swordsmen (kind 0) or bowmen (kind 1).
    More { kind: u8 },
    /// Wish −1.
    Less { kind: u8 },
    /// Wishes = slot counts.
    Fill,
    /// Cancel orders, keep one soldier.
    ReleaseAllButOne,
}

/// A shot of a tower bowman / stone thrower in progress.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct SlotShot {
    pub next: u32,
    pub until: u32,
    pub target: Id,
    pub target_uid: u32,
    pub stone: bool,
}

/// An occupied-able military building.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tower {
    pub uid: u32,
    pub occupied: bool,
    /// Soldier per spot (0 = empty), spots in buildingInfo order.
    pub slots: Vec<Id>,
    pub top: Vec<bool>,
    pub above_door: usize,
    /// Wanted soldiers (swordsmen, bowmen).
    pub wish: [u8; 2],
    pub door: Id,
    pub door_invulnerable: bool,
    pub fortified_until: u32,
    pub guard: Id,
    pub guard_since: u32,
    pub next_periodic: u32,
    pub shots: Vec<SlotShot>,
    pub max_hp: i32,
}

/// A barracks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Barracks {
    pub uid: u32,
    pub next: u32,
    pub last_class: u8,
}

/// Per-player military state.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MilPlayer {
    /// Alliance id (players with the same id are allies). Default: own id.
    pub alliance: u8,
    /// Fighting strength, 256 = 100 %.
    pub offence: i32,
    pub defence: i32,
    /// Script/AI override in percent (0 = none).
    pub strength_override: i32,
    /// Has lost.
    pub lost: bool,
    /// Unused (an earlier defeat heuristic; kept for state compatibility).
    pub armed: bool,
    /// Recruitment orders, 100 = endless.
    pub recruit: [u8; 10],
    /// Control groups 0..9.
    pub groups: Vec<Vec<Id>>,
    /// Current spell costs and cast counters (mana is in `PlayerState`).
    pub spell_cost: Vec<i32>,
    pub spell_casts: Vec<u32>,
    pub kills: u32,
    pub losses: u32,
    pub towers_captured: u32,
    pub towers_lost: u32,
    pub soldiers_produced: u32,
    /// Has lost because he gave up (`agreed.rs`).
    pub gave_up: bool,
    /// An advantage or a burden, see [`Game::set_handicap`].
    pub handicap: Handicap,
    /// He has given up for good: his people stand still (`rest.rs`).
    pub stands: bool,
}

/// Cosmetic events for the client (missiles, deaths, warnings); cleared
/// every tick, not part of the saved state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MilEvent {
    /// A missile (arrow, stone, dart) flying from `from` to `to`, leaving
    /// at `start` (start delay 15 ticks, cosmetic).
    Missile {
        from: Pos,
        to: Pos,
        start: u32,
        kind: u8,
        /// Missile kind of the original (`missile::*`).
        missile: u8,
        /// Who stands on a tower throws from up there: his place in pixels from the
        /// middle of the cell `from`.
        lift: (i32, i32),
    },
    /// A unit died; `angel` 1..3 is the angel type (RNG draw).
    Died { at: Pos, owner: u8, angel: u8 },
    /// A player's building was captured.
    Captured { building: Id, from: u8, to: u8 },
    /// A spell was cast.
    Spell { player: u8, spell: u8, at: Pos },
    /// A player lost (event 0x38).
    Lost { player: u8 },
    /// The game is won by an alliance (event 0x37).
    Won { alliance: u8 },
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Military {
    pub players: Vec<MilPlayer>,
    pub units: BTreeMap<Id, Unit>,
    pub towers: BTreeMap<Id, Tower>,
    pub barracks: BTreeMap<Id, Barracks>,
    /// Lookout towers: alarm currently on.
    pub lookouts: BTreeMap<Id, (u32, bool)>,
    /// Civilians on foreign land: (uid, walks so far, or whose land he was put down on; `flight.rs`).
    pub fleeing: BTreeMap<Id, (u32, u8)>,
    /// Winning alliance.
    pub winner: Option<u8>,
    /// Pending timed effects (spells).
    pub future: Vec<crate::magic::Future>,
    /// Lifted-fog spots (oracle spell): (cell, player, until tick).
    #[serde(default)]
    pub fog_spots: Vec<(Pos, u8, u32)>,
    /// Specialists and donkeys: they are no fighters, but fighters look for
    /// them as well (id → unique id, looked up every 16 ticks).
    pub others: BTreeMap<Id, u32>,
    /// Influence gate: per 16×16 square, which alliance has a warrior-typed
    /// entity in this or a neighbouring square; [`NOBODY_NEAR`] and
    /// [`SEVERAL_NEAR`] are no alliances (derived).
    #[serde(skip)]
    pub gate: Vec<u16>,
    /// Border-stone bit per cell (derived, cosmetic).
    #[serde(skip)]
    pub border: Pieces<bool>,
    #[serde(skip)]
    pub events: Vec<MilEvent>,
    /// Bumped whenever land may have changed hands or lost its tower; for matches with
    /// guests (derived).
    #[serde(skip)]
    pub land_version: u32,
}

pub const MAX_DOOR_HP: i32 = 50;

/// Ticks in which a damaged house gets one point better (`Tweaks::houses_heal`): towers need as
/// many on average.
const HOUSE_HEALS: u32 = 45;

const NOBODY_NEAR: u16 = u16::MAX;
const SEVERAL_NEAR: u16 = u16::MAX - 1;

impl Game {
    /// Military setup after a map was loaded: players, map soldiers,
    /// manned start towers.
    pub fn init_military(&mut self, map: &wusel_formats::map::MapFile) {
        let n = self.players.len();
        self.mil.players = (0..n)
            .map(|i| MilPlayer {
                alliance: i as u8 + 1,
                ..Default::default()
            })
            .collect();
        for p in 1..=n as u8 {
            self.init_spell_costs(p);
        }
        // soldiers from the settler chunk become units
        for id in self.entities.ids() {
            let Some(e) = self.entities.get(id) else {
                continue;
            };
            if let Kind::Settler(s) = &e.kind {
                if is_unit(s.stype) {
                    self.make_unit(id);
                }
            }
        }
        // manned buildings
        if let Ok(bs) = map.buildings() {
            for b in bs {
                if !b.manned || !bt::is_tower(b.kind as u16) {
                    continue;
                }
                let at = Pos::new(b.x as i32, b.y as i32);
                if !self.world.inside(at) {
                    continue;
                }
                let bid = self.world.map_obj[self.world.idx(at)];
                if self.entities.building(bid).is_none() {
                    continue;
                }
                self.ensure_tower(bid);
                for k in 0..6usize {
                    for _ in 0..b.soldiers[k] {
                        let who = 29 + k as u16;
                        let dark = self.dark_playable(b.player);
                        let who = if dark { Self::dark_people_of_map(who).unwrap_or(who) } else { who };
                        self.add_soldier_inside(bid, who, true);
                    }
                }
            }
        }
        self.recompute_strength();
        self.rebuild_border();
    }

    /// Put a settler under military control.
    pub fn make_unit(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let uid = e.uid;
        let (tribe, stype) = match &e.kind {
            Kind::Settler(s) => (e.tribe, s.stype),
            _ => return,
        };
        let max = self.full_hp(e.owner, tribe, stype);
        let tick = self.tick;
        if let Some(e) = self.entities.get_mut(id) {
            if e.health <= 0 || e.health > max {
                e.health = max;
            }
            if let Kind::Settler(s) = &mut e.kind {
                s.activity = Activity::Military;
                s.anim = 0;
                s.home = 0;
            }
        }
        let mut u = Unit::new(uid);
        u.next_full = tick;
        u.heal_charges = self
            .rules()
            .config
            .int("LOGIC", "MedicNumberOfHealings", 1)
            .max(0) as u8;
        self.mil.units.insert(id, u);
        if !self.sched.is_registered(id) {
            self.sched.register(id, 1);
        }
    }

    pub fn settler_values(
        &self,
        tribe: u8,
        stype: u16,
    ) -> Option<&wusel_formats::gamedata::SettlerInfo> {
        let rules = self.rules.as_ref()?;
        rules
            .data
            .settlers
            .get(tribe as usize)?
            .get(&(stype as i32))
    }

    pub fn max_hp(&self, tribe: u8, stype: u16) -> i32 {
        if stype == DOOR_TYPE {
            return self.door_max_hp();
        }
        self.settler_values(tribe, stype)
            .map_or(100, |s| s.health.clamp(1, 2000))
    }

    /// The same for somebody of this player.
    pub fn full_hp(&self, owner: u8, tribe: u8, stype: u16) -> i32 {
        let usual = self.max_hp(tribe, stype);
        if stype == DOOR_TYPE || !is_unit(stype) { usual } else { self.handicap(owner).health(usual, 1) }
    }

    pub fn handicap(&self, player: u8) -> Handicap {
        self.mil.players.get(player.wrapping_sub(1) as usize).map_or(Handicap::NONE, |p| p.handicap)
    }

    /// People who live in a house of this player.
    pub fn residents(&self, owner: u8, info: &wusel_formats::gamedata::BuildingInfo) -> u16 {
        self.handicap(owner).settlers(info.dummy.clamp(0, 200) as u32) as u16
    }

    /// An advantage or a burden for a player, from the beginning of the match. (What is there
    /// already gets what goes with it.)
    pub fn set_handicap(&mut self, player: u8, handicap: Handicap) {
        let units: Vec<(Id, i32)> = (self.mil.units.keys())
            .filter_map(|&id| self.entities.get(id).filter(|e| e.owner == player).map(|e| (id, e.tribe)))
            .map(|(id, tribe)| (id, self.full_hp(player, tribe, self.entities.settler(id).map_or(0, |s| s.stype))))
            .collect();
        let houses: Vec<(Id, u16)> = (self.entities.of(player))
            .filter(|e| e.owner == player && e.alive)
            .filter_map(|e| if let Kind::Building(b) = &e.kind { Some((e.id, b)) } else { None })
            .filter(|(_, b)| b.to_release > 0 && b.site.is_none())
            .filter_map(|(id, b)| Some((id, self.building_info(self.tribe_of(player), b.btype)?)))
            .filter(|(_, info)| info.house_kind == crate::ids::house::RESIDENCE)
            .map(|(id, info)| (id, self.residents(player, &info)))
            .collect();
        let Some(p) = self.mil_player(player) else { return };
        p.handicap = handicap.limited();
        for (id, before) in units {
            let (tribe, stype) = (self.entities.get(id).map_or(0, |e| e.tribe), self.entities.settler(id).map_or(0, |s| s.stype));
            let full = self.full_hp(player, tribe, stype);
            if let Some(e) = self.entities.get_mut(id) {
                e.health = if e.health >= before { full } else { e.health.min(full) };
            }
        }
        for (id, before) in houses {
            let kind = self.entities.building(id).map_or(0, |b| b.btype);
            let Some(info) = self.building_info(self.tribe_of(player), kind) else { continue };
            let now = self.residents(player, &info);
            if let Some(b) = self.entities.building_mut(id) {
                b.to_release = (b.to_release + now).saturating_sub(before);
            }
            if let Some(p) = self.player_mut(player) {
                p.beds = (p.beds + u32::from(now)).saturating_sub(before.into());
            }
        }
        self.recompute_strength();
    }

    /// Hit points of a settler and how many he can have, `None` for everything else. Specialists
    /// and workers have none of their own before somebody hurts them: they are well.
    pub fn settler_hp(&self, id: Id) -> Option<(i32, i32)> {
        let e = self.entities.get(id)?;
        let Kind::Settler(s) = &e.kind else { return None };
        let max = self.full_hp(e.owner, e.tribe, s.stype).max(1);
        Some((if e.health <= 0 { max } else { e.health.min(max) }, max))
    }

    pub fn door_max_hp(&self) -> i32 {
        self.rules()
            .config
            .int("LOGIC", "MaxTowerDoorHealth", MAX_DOOR_HP)
            .max(1)
    }

    pub fn base_damage(&self, tribe: u8, stype: u16) -> i32 {
        self.settler_values(tribe, stype)
            .map_or(10, |s| s.damage.max(0))
    }

    pub fn alliance(&self, player: u8) -> u8 {
        self.mil
            .players
            .get(player.wrapping_sub(1) as usize)
            .map_or(player, |p| p.alliance)
    }

    /// Owners `a` and `b` are enemies.
    pub fn enemies(&self, a: u8, b: u8) -> bool {
        a != 0 && b != 0 && self.alliance(a) != self.alliance(b)
    }

    pub fn mil_player(&mut self, player: u8) -> Option<&mut MilPlayer> {
        self.mil.players.get_mut(player.wrapping_sub(1) as usize)
    }

    /// Unit record of a live entity (uid checked).
    pub fn unit(&self, id: Id) -> Option<&Unit> {
        let u = self.mil.units.get(&id)?;
        let e = self.entities.get(id)?;
        (e.alive && e.uid == u.uid).then_some(u)
    }

    pub fn unit_mut(&mut self, id: Id) -> Option<&mut Unit> {
        let uid = self.entities.get(id).filter(|e| e.alive)?.uid;
        self.mil.units.get_mut(&id).filter(|u| u.uid == uid)
    }

    /// The entity stands on the map (READY and placed).
    pub fn on_map(&self, id: Id) -> bool {
        self.entities.get(id).is_some_and(|e| {
            e.alive && self.world.inside(e.pos) && self.world.map_obj[self.world.idx(e.pos)] == id
        })
    }

    // ---------------------------------------------------------- strength

    fn strength_divisor(&self) -> i64 {
        match self.rules().config.int("LOGIC", "FightingStrengthDivisor", 1000) {
            d if d <= 0 => 1000,
            d => d.into(),
        }
    }

    /// Everybody begins with this, of 256. (For more players than the original has: as for its
    /// eight.)
    fn strength_at_first(&self) -> i64 {
        match self.tweaks.quarter_strength && self.strength_as_for().is_none() {
            true => 64,
            false => self.strength_by_players(),
        }
    }

    fn strength_by_players(&self) -> i64 {
        768 / (self.strength_as_for().unwrap_or(self.players.len().min(8)) as i64 + 4)
    }

    /// By player: the material in all buildings, that in ornaments, and how many complete sets
    /// of them there are.
    fn strength_material(&self) -> Vec<(i64, i64, i64)> {
        let mut all = vec![(0i64, 0i64, 0i64); self.players.len() + 1];
        let mut sets = vec![[0i32; 12]; self.players.len() + 1];
        let rules = self.rules();
        for e in self.entities.iter() {
            let Kind::Building(b) = &e.kind else { continue };
            if !e.alive || b.site.is_some() || e.owner == 0 || e.owner as usize > self.players.len()
            {
                continue;
            }
            let Some(info) = rules
                .data
                .buildings
                .get(e.tribe as usize)
                .and_then(|m| m.get(&(b.btype as i32)))
            else {
                continue;
            };
            let m = (info.stone + info.boards + 2 * info.gold) as i64;
            all[e.owner as usize].0 += m;
            if (bt::EYECATCHER_FIRST..=bt::EYECATCHER_LAST).contains(&b.btype) {
                all[e.owner as usize].1 += m;
                sets[e.owner as usize][(b.btype - bt::EYECATCHER_FIRST) as usize] += 1;
            }
        }
        for (a, s) in all.iter_mut().zip(sets) {
            a.2 = s.into_iter().min().unwrap_or(0).into();
        }
        all
    }

    /// What the strength of somebody's soldiers abroad comes from, each of 256: what everybody
    /// begins with, buildings, ornaments, complete sets of these. Together that may be more than
    /// the strength: beyond half of 256 only a part counts. `None`: it is fixed.
    pub fn strength_parts(&self, player: u8) -> Option<[i32; 4]> {
        let p = usize::from(player).checked_sub(1).filter(|p| *p < self.players.len())?;
        if self.players[p].tribe == DARK_TRIBE || self.mil.players[p].strength_override > 0 {
            return None;
        }
        let (all, ornaments, sets) = self.strength_material()[p + 1];
        let of = |material: i64| (material * 256 / self.strength_divisor()) as i32;
        Some([self.strength_at_first() as i32, of(all - ornaments), of(3 * ornaments), 30 * sets as i32])
    }

    /// Fighting strength of every player.
    pub fn recompute_strength(&mut self) {
        let divisor = self.strength_divisor();
        let ignore = self
            .rules()
            .config
            .int("LOGIC", "DbgIgnoreFightingStrength", 0)
            == 1;
        let base = self.strength_at_first();
        for (p, (mut mat, eye, k)) in self.strength_material().into_iter().enumerate().skip(1) {
            let tribe = self.players[p - 1].tribe;
            let mut t: i64;
            let played = self.dark_playable(p as u8);
            if played {
                mat = i64::from(self.dark.players[p - 1].land) / i64::from(crate::dark::play::LAND_PER_UNIT);
            }
            if tribe == DARK_TRIBE && !played {
                t = 256;
            } else {
                // bonus material: AI at difficulty ≥ 2 counts all material
                let b = if self.ai_bonus_level(p as u8, crate::ai::steer::dial::FAIR_STRENGTH) >= 2 {
                    mat
                } else {
                    2 * eye
                };
                t = base + ((mat + b) * 256 + 127) / divisor + 30 * k;
                if t > 128 {
                    t = 128 + (t - 128) / 2;
                }
                if t > 256 {
                    t = 256 + (t - 256) / 2;
                }
                if t > 320 {
                    t = 320 + (t - 320) / 2;
                }
                t = t.min(384);
                let o = self.mil.players[p - 1].strength_override;
                if o > 0 {
                    // (a map was made for the limits of the original)
                    t = (o as i64 * 256 / 100).clamp(self.strength_by_players(), 384);
                }
            }
            if ignore {
                t = 256;
            }
            let off = t.max(1) as i32;
            let mp = &mut self.mil.players[p - 1];
            let def = if off <= 256 { 256 } else { 256 + (off - 256) / 2 };
            mp.offence = mp.handicap.strength(off, 256);
            mp.defence = mp.handicap.strength(def, 256);
        }
    }

    pub fn offence(&self, player: u8) -> i32 {
        self.mil
            .players
            .get(player.wrapping_sub(1) as usize)
            .map_or(256, |p| p.offence.max(1))
    }

    pub fn defence(&self, player: u8) -> i32 {
        self.mil
            .players
            .get(player.wrapping_sub(1) as usize)
            .map_or(256, |p| p.defence.max(1))
    }

    /// Strength used by a fighter of `owner` standing at `pos`.
    pub fn strength_at(&self, owner: u8, pos: Pos) -> i32 {
        let land = self.world.owner_at(pos);
        if land != 0 && self.alliance(land) == self.alliance(owner) {
            self.defence(owner)
        } else {
            self.offence(owner)
        }
    }

    // ---------------------------------------------------------- gate

    /// Rebuild the influence gate from all warrior-typed entities.
    pub fn rebuild_gate(&mut self) {
        if self.tick % 16 == 0 {
            let other = |e: &&Entity| {
                e.alive && matches!(&e.kind, Kind::Settler(s) if matches!(warrior_type(s.stype), wt::MISC | wt::DONKEY))
            };
            self.mil.others = self.entities.iter().filter(other).map(|e| (e.id, e.uid)).collect();
        }
        let (sq, rows) = self.world.squares(16);
        let mut gate = vec![NOBODY_NEAR; (sq * rows) as usize];
        let mut mark = |p: Pos, a: u8| {
            let a = u16::from(a);
            let (vx, vy) = (p.x / 16, p.y / 16);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (x, y) = (vx + dx, vy + dy);
                    if x >= 0 && y >= 0 && x < sq && y < rows {
                        let near = &mut gate[(y * sq + x) as usize];
                        *near = if *near == NOBODY_NEAR || *near == a { a } else { SEVERAL_NEAR };
                    }
                }
            }
        };
        for (&id, u) in &self.mil.units {
            if u.inside {
                continue;
            }
            if let Some(e) = self.entities.get(id) {
                if e.alive && e.uid == u.uid {
                    mark(e.pos, self.alliance(e.owner));
                }
            }
        }
        for (&id, &uid) in &self.mil.others {
            if self.on_map(id) {
                if let Some(e) = self.entities.get(id).filter(|e| e.uid == uid) {
                    mark(e.pos, self.alliance(e.owner));
                }
            }
        }
        for (&id, t) in &self.mil.towers {
            if let Some(e) = self.entities.get(id) {
                if e.alive && e.uid == t.uid {
                    mark(e.pos, self.alliance(e.owner));
                }
            }
        }
        for (p, owner) in self.vehicle_gate_marks() {
            mark(p, self.alliance(owner));
        }
        // manakopters (vehicles weigh 1)
        for (&id, k) in &self.dark.kopters {
            if let Some(e) = self.entities.get(id) {
                if e.alive && e.uid == k.uid {
                    mark(e.pos, self.alliance(e.owner));
                }
            }
        }
        self.mil.gate = gate;
    }

    /// Some enemy warrior-typed entity is within roughly 16–32 cells.
    pub fn enemy_near(&self, pos: Pos, owner: u8) -> bool {
        let sq = self.world.squares(16).0;
        let i = ((pos.y / 16) * sq + pos.x / 16) as usize;
        let mine = u16::from(self.alliance(owner));
        self.mil.gate.get(i).is_some_and(|&near| near != NOBODY_NEAR && near != mine)
    }

    /// An enemy fighter (wt 2–5) of `owner` stands within `r` cells of `p`.
    pub fn enemy_fighter_within(&self, p: Pos, owner: u8, r: i32) -> bool {
        // (what is known of the neighbourhood reaches 16 to 32 cells)
        if r <= 32 && !self.enemy_near(p, owner) {
            return false;
        }
        self.mil.units.iter().any(|(&id, u)| {
            !u.inside
                && self.entities.get(id).is_some_and(|e| {
                    e.alive
                        && e.uid == u.uid
                        && self.at_war(owner, e.owner)
                        && e.pos.dist(p) <= r
                        && matches!(&e.kind, Kind::Settler(s) if (2..=5).contains(&warrior_type(s.stype)))
                })
        })
    }

    /// The same for war machines and warships, which the original's lookout towers do not report.
    pub(crate) fn enemy_machine_within(&self, p: Pos, owner: u8, r: i32) -> bool {
        self.entities.iter().any(|e| {
            e.alive
                && matches!(&e.kind, Kind::Vehicle(v) if v.ready() && v.aboard == 0 && crate::vehicle::is_armed(v.vtype))
                && self.enemies(owner, e.owner)
                && e.pos.dist(p) <= r
        })
    }

    /// Whether anything military of an enemy is near: soldiers, priests, machines, ships.
    pub(crate) fn enemy_force_within(&self, p: Pos, owner: u8, r: i32) -> bool {
        let force = |e: &Entity| match &e.kind {
            Kind::Settler(s) => (2..=6).contains(&warrior_type(s.stype)),
            Kind::Vehicle(v) => {
                (crate::vehicle::is_armed(v.vtype) || v.vtype == crate::vehicle::vt::FERRY) && v.ready() && v.aboard == 0
            }
            _ => false,
        };
        self.entities.iter().any(|e| {
            e.alive && e.pos.dist(p) <= r && force(e) && self.at_war(owner, e.owner) && self.on_map(e.id)
        })
    }

    // ---------------------------------------------------------- targets

    /// Warrior type and target flags of an entity.
    pub fn target_props(&self, id: Id) -> Option<(u8, u8)> {
        let e = self.entities.get(id)?;
        if !e.alive {
            return None;
        }
        match &e.kind {
            Kind::Settler(s) => {
                if s.stype == DOOR_TYPE {
                    let t = self.mil.towers.get(&s.home)?;
                    let inv = t.door_invulnerable || t.fortified_until > self.tick;
                    return Some((
                        wt::DOOR,
                        if inv {
                            tf::VISIBLE
                        } else {
                            tf::MELEE | tf::VISIBLE
                        },
                    ));
                }
                let u = self.unit(id);
                if u.is_some_and(|u| u.guard) {
                    return Some((wt::DOOR, tf::MELEE | tf::VISIBLE));
                }
                // a disguised thief/saboteur cannot be hit, a donkey only
                // while he brings goods to a market place
                let idle = s.stype == crate::ids::settler::DONKEY && !self.trade_loaded(id);
                let mut f = if self.is_disguised(id) || idle {
                    0
                } else {
                    tf::MELEE | tf::RANGED
                };
                if s.visible {
                    f |= tf::VISIBLE;
                }
                if u.is_some_and(|u| u.invisible_until > self.tick) {
                    f |= tf::INVISIBLE;
                }
                Some((warrior_type(s.stype), f))
            }
            Kind::Building(b) => {
                if bt::is_tower(b.btype) && b.site.is_none() {
                    Some((wt::MIL_BUILDING, tf::MELEE | tf::RANGED | tf::VISIBLE))
                } else {
                    Some((wt::NONE, 0))
                }
            }
            Kind::Vehicle(_) => self.vehicle_target_props(id), // vehicle.rs
            _ => None,
        }
    }

    /// Priority of `t` as a target of class `c` owned by `owner`, if valid.
    pub fn valid_target(&self, owner: u8, c: Class, t: Id) -> Option<u8> {
        let e = self.entities.get(t)?;
        if self.stands(owner) {
            return None;
        }
        if crate::dark::is_kopter(self, t) {
            // only bowmen can shoot a manakopter
            return (c == Class::Bo && e.alive && self.at_war(owner, e.owner)).then_some(6);
        }
        if !self.on_map(t) || !self.at_war(owner, e.owner) {
            return None;
        }
        let (w, f) = self.target_props(t)?;
        let settler = matches!(e.kind, Kind::Settler(_));
        if (w == 0 && !settler) || f & tf::INVISIBLE != 0 {
            return None;
        }
        let p = props(c);
        // ships and machines of war (8 to 11), if the match lets everybody who shoots go for them
        let machine = (8..=11).contains(&w)
            && self.numbers().shooters_machines != 0
            && matches!(c, Class::B | Class::C | Class::M);
        if p.excluded & (1 << w) != 0 && !machine || f & p.requires != p.requires {
            return None;
        }
        Some(if machine && c != Class::M { 3 } else { p.prio[w as usize] })
    }

    // ---------------------------------------------------------- damage

    /// Damage of an attack by unit `id` before the target's Decrease.
    pub fn attack_damage(&mut self, id: Id, building: bool) -> i32 {
        let Some(e) = self.entities.get(id) else {
            return 0;
        };
        let (owner, tribe, pos) = (e.owner, e.tribe, e.pos);
        let stype = self.entities.settler(id).map_or(0, |s| s.stype);
        let mut d = self.base_damage(tribe, stype);
        if building && class_of(stype) == Some(Class::A) {
            let siege = self.numbers().siege[level(stype).clamp(1, 3) as usize - 1];
            d = if siege < 0 { d } else { siege };
        }
        let s = self.strength_at(owner, pos);
        d = (s * d + 127) >> 8;
        if d == 0 {
            d = 1;
        }
        let tick = self.tick;
        let (blood, squad) = self
            .unit(id)
            .map_or((false, false), |u| (u.bloodlust_until > tick, u.squad));
        let squad = if self.tweaks.agreed.leader_around() { self.led_from_near(id) } else { squad };
        if blood {
            let inc = self
                .rules()
                .config
                .int("MAGIC", "BloodlustDmgIncrease256", 256);
            d += (d * inc + 127) >> 8;
        }
        if squad {
            let misc = self
                .settler_values(tribe, SQUAD_LEADER)
                .map_or(10, |s| if s.misc > 0 { s.misc } else { 10 });
            let bonus256 = misc * 256 / 100;
            let mut b = bonus256 * d;
            if (self.rng.next() as i32 & 0xFF) < (b & 0xFF) {
                b += 256;
            }
            d += b >> 8;
        }
        d
    }

    /// What a hit of `d` takes from a building.
    pub fn building_damage(&self, tribe: u8, btype: u16, d: i32) -> i32 {
        let armor = self.building_info(tribe, btype).map_or(5, |i| i.armor);
        let left = if self.numbers().armor_share != 0 { d * (256 - armor) >> 8 } else { d - armor };
        (left / 2).max(1)
    }

    /// `target` takes a hit of `d` from a unit of `attacker_owner`.
    pub fn decrease(&mut self, target: Id, d: i32, attacker_owner: u8) {
        let Some(e) = self.entities.get(target) else {
            return;
        };
        // (nothing hits anybody in peace, whatever has been on its way)
        if !e.alive || self.peace() && self.enemies(e.owner, attacker_owner) {
            return;
        }
        let (tribe, owner, at) = (e.tribe, e.owner, e.pos);
        if attacker_owner != 0 && owner != 0 && attacker_owner != owner && !self.is_guest(owner) {
            self.happens(Happened::Hit { player: owner, at, by: attacker_owner });
        }
        self.wrongs(owner, attacker_owner, grudge::HIT);
        let Some(e) = self.entities.get(target) else { return };
        // loaded donkeys and carts drop their goods and are not hurt
        let bearer = match &e.kind {
            Kind::Settler(s) => s.stype == crate::ids::settler::DONKEY,
            Kind::Vehicle(v) => v.vtype == crate::vehicle::vt::CART && !v.foundation,
            _ => false,
        };
        if bearer {
            self.trade_robbed(target);
            return;
        }
        let eff = match &e.kind {
            Kind::Settler(s) if s.stype == crate::dark::MANAKOPTER => {
                // manakopter armour
                let a = self.kopter_armor();
                if d <= a { 1 } else { d - a }
            }
            Kind::Settler(s) => {
                let w = warrior_type(s.stype);
                let unit = self.unit(target);
                let selectable = (2..=7).contains(&w) && !unit.is_some_and(|u| u.guard);
                if selectable {
                    let mut d = d;
                    if unit.is_some_and(|u| u.shield_until > self.tick) {
                        let f = self
                            .rules()
                            .config
                            .int("MAGIC", "ShieldDmgDecrease256", 128);
                        d = (d * f) >> 8;
                    }
                    if tribe == DARK_TRIBE {
                        d -= 1;
                    }
                    let usual = if s.stype == SQUAD_LEADER { 2 } else { 0 };
                    d -= self.settler_values(tribe, s.stype).map_or(usual, |v| v.armor.max(0));
                    d.max(1)
                } else {
                    d
                }
            }
            Kind::Building(b) => self.building_damage(tribe, b.btype, d),
            Kind::Vehicle(_) => self.vehicle_damage(target, d), // vehicle.rs
            _ => return,
        };
        let tick = self.tick;
        // a hit tower guard resets his "nobody here" timer
        if let Some(u) = self.unit(target) {
            if u.guard {
                let b = u.building;
                if let Some(t) = self.mil.towers.get_mut(&b) {
                    t.guard_since = tick;
                }
            }
        }
        let e = self.entities.get_mut(target).unwrap();
        if matches!(e.kind, Kind::Settler(_)) && e.health <= 0 {
            // civilians have no health set: start from their maximum
            let stype = self.entities.settler(target).map_or(0, |s| s.stype);
            let m = self.max_hp(tribe, stype);
            self.entities.get_mut(target).unwrap().health = m;
        }
        let e = self.entities.get_mut(target).unwrap();
        e.health -= eff;
        let dead = e.health <= 0;
        if self.numbers().thief_drops != 0 {
            self.thief_hurt(target);
        }
        if dead {
            self.entities.get_mut(target).unwrap().health = 0;
            self.kill_entity(target, attacker_owner);
        }
    }

    /// An entity dies: statistics, angel draw, removal.
    pub fn kill_entity(&mut self, id: Id, killer: u8) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        if !e.alive {
            return;
        }
        let (owner, pos, tribe) = (e.owner, e.pos, e.tribe);
        match &e.kind {
            Kind::Building(b) => {
                let btype = b.btype;
                self.culprit = if killer == owner { 0 } else { killer };
                if bt::is_tower(btype) {
                    if let Some(p) = self.mil_player(owner) {
                        p.towers_lost += 1;
                    }
                    self.destroy_military(id, true);
                } else {
                    self.burn_building(id);
                }
                self.culprit = 0;
            }
            Kind::Settler(s) => {
                let stype = s.stype;
                let visible = s.visible;
                if stype == crate::dark::MANAKOPTER {
                    self.kopter_destroyed(id, killer);
                    return;
                }
                if stype == DOOR_TYPE {
                    let tower = s.home;
                    self.remove_from_map(id);
                    self.door_killed(tower);
                    return;
                }
                self.happens_to(id, |player, unit, at| Happened::Died { player, unit, stype, at, by: killer });
                let w = warrior_type(stype);
                let fleeing = self.flees(id);
                if visible && ((2..=6).contains(&w) || fleeing) {
                    let r = self.rng.next();
                    let angel = if r < 33 * 65536 / 100 {
                        1
                    } else if r < 66 * 65536 / 100 {
                        2
                    } else {
                        3
                    };
                    self.mil.events.push(MilEvent::Died {
                        at: pos,
                        owner,
                        angel,
                    });
                }
                self.wrongs(owner, killer, grudge::DEATH);
                if killer != 0 && killer != owner {
                    if let Some(p) = self.mil_player(killer) {
                        p.kills += 1;
                    }
                    if let Some(p) = self.mil_player(owner) {
                        p.losses += 1;
                    }
                }
                let unit = self.mil.units.get(&id).cloned();
                let tool = if visible && matches!(w, wt::NONE | wt::MISC) && self.tweaks.tools_left > 1 { self.tool_of(tribe, stype) } else { 0 };
                self.remove_from_map(id);
                if tool != 0 {
                    self.drop_goods(pos, tool, 1);
                }
                if let Some(u) = unit {
                    if let Some(r) = &u.recruit {
                        for &(p, n) in &r.goods {
                            if let Some(pl) = self.entities.pile_mut(p) {
                                pl.leaving = pl.leaving.saturating_sub(n);
                            }
                        }
                    }
                    if u.guard {
                        self.guard_gone(u.building, id);
                    } else if u.inside {
                        self.leave_slot(u.building, id);
                    }
                }
            }
            Kind::Vehicle(_) => self.destroy_vehicle(id, killer), // vehicle.rs
            _ => {}
        }
    }

    /// Remove a settler from the world for good (no statistics).
    pub fn remove_from_map(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let (pos, alive) = (e.pos, e.alive);
        if alive {
            self.never_arrives(id);
        }
        self.release_spec_target(id);
        if self.world.inside(pos) {
            let i = self.world.idx(pos);
            if self.world.map_obj[i] == id {
                self.world.map_obj[i] = 0;
            }
        }
        if let Some(e) = self.entities.get_mut(id) {
            e.alive = false;
        }
        self.mil.units.remove(&id);
        self.mil.fleeing.remove(&id);
        self.sched.bury(id);
    }

    /// A non-military building burns down (territory loss, Thor's hammer…).
    pub fn burn_building(&mut self, id: Id) {
        let Some(btype) = self.entities.building(id).map(|b| b.btype) else {
            return;
        };
        if bt::is_tower(btype) {
            self.destroy_military(id, true);
            return;
        }
        self.notice_for(id, Notice::Destroyed);
        if let Some(owner) = self.entities.get(id).map(|e| e.owner) {
            self.wrongs(owner, self.culprit, grudge::HOUSE);
        }
        self.mil.barracks.remove(&id);
        self.mil.lookouts.remove(&id);
        // recruits on their way give up
        let recruits: Vec<Id> = self
            .mil
            .units
            .iter()
            .filter(|(_, u)| u.recruit.as_ref().is_some_and(|r| r.barracks == id))
            .map(|(&i, _)| i)
            .collect();
        for r in recruits {
            self.cancel_recruit(r);
        }
        self.demolish(id, false);
    }

    // ---------------------------------------------------------- tick

    /// Per-tick military work, run before the entity updates.
    pub fn military_tick(&mut self) {
        self.mil.events.clear();
        if self.mil.players.len() != self.players.len() {
            // a game created without military setup
            let n = self.players.len();
            while self.mil.players.len() < n {
                let a = self.mil.players.len() as u8 + 1;
                self.mil.players.push(MilPlayer {
                    alliance: a,
                    ..Default::default()
                });
                self.init_spell_costs(a);
            }
        }
        if self.mil.border.len() != self.world.cells() {
            self.rebuild_border();
        }
        self.rebuild_gate();
        let t = self.tick;
        if t % 16 == 1 {
            self.recompute_strength();
        }
        self.civilians_flee();
        // Defeat/victory: the script update's default check (script.rs)
        if t % 31 == 5 {
            self.lookout_alarms();
        }
        if t % HOUSE_HEALS == 7 && self.tweaks.houses_heal {
            self.houses_heal();
        }
        self.run_future();
        if t % 64 == 33 {
            self.cleanup_military();
        }
    }

    /// Every damaged house that is finished gets a little better, as towers do by themselves
    /// (`Tweaks::houses_heal`).
    fn houses_heal(&mut self) {
        let mut hurt: Vec<Id> = Vec::new();
        for e in self.entities.iter().filter(|e| e.alive) {
            if matches!(&e.kind, Kind::Building(b) if b.site.is_none() && !bt::is_tower(b.btype)) && self.house_health(e.id).is_some_and(|(now, all)| now < all) {
                hurt.push(e.id);
            }
        }
        for id in hurt {
            self.entities.get_mut(id).unwrap().health += 1;
        }
    }

    /// What a house has left of its health, and all of it. Nothing for those that have none.
    pub fn house_health(&self, id: Id) -> Option<(i32, i32)> {
        let e = self.entities.get(id).filter(|e| e.alive)?;
        let b = self.entities.building(id)?;
        let all = match self.mil.towers.get(&id) {
            Some(t) => t.max_hp,
            // (a tower that stands since a moment has its record soon)
            None => full_health(&self.building_info(e.tribe, b.btype)?),
        };
        (all > 0).then(|| (e.health.clamp(0, all), all))
    }

    /// Drop records of entities that no longer exist.
    fn cleanup_military(&mut self) {
        let ents = &self.entities;
        let alive = |id: Id, uid: u32| ents.get(id).is_some_and(|e| e.alive && e.uid == uid);
        self.mil.units.retain(|&id, u| alive(id, u.uid));
        self.mil.fleeing.retain(|&id, f| alive(id, f.0));
        self.mil.barracks.retain(|&id, b| alive(id, b.uid));
        self.mil.lookouts.retain(|&id, l| alive(id, l.0));
        let dead: Vec<Id> = self
            .mil
            .towers
            .iter()
            .filter(|(id, t)| !alive(**id, t.uid))
            .map(|(&id, _)| id)
            .collect();
        for id in dead {
            self.mil.towers.remove(&id);
        }
        // units that other code set idle come back under military control
        let stray: Vec<Id> = self
            .mil
            .units
            .keys()
            .copied()
            .filter(|&id| {
                self.entities
                    .settler(id)
                    .is_some_and(|s| matches!(s.activity, Activity::Idle))
            })
            .collect();
        for id in stray {
            if let Some(s) = self.entities.settler_mut(id) {
                s.activity = Activity::Military;
            }
            if !self.sched.is_registered(id) && self.unit(id).is_some_and(|u| !u.inside) {
                self.sched.register(id, 1);
            }
        }
    }

    /// Number of occupied military buildings of a player.
    pub fn occupied_towers(&self, player: u8) -> usize {
        self.mil
            .towers
            .iter()
            .filter(|(id, t)| {
                t.occupied
                    && self
                        .entities
                        .get(**id)
                        .is_some_and(|e| e.alive && e.uid == t.uid && e.owner == player)
            })
            .count()
    }

    /// Player `p` has lost.
    pub fn defeated(&self, p: u8) -> bool {
        self.mil
            .players
            .get(p.wrapping_sub(1) as usize)
            .is_some_and(|m| m.lost)
    }

    /// Winning alliance, once decided.
    pub fn winner(&self) -> Option<u8> {
        self.mil.winner
    }

    // ---------------------------------------------------------- helpers

    /// What a soldier does who strikes, shoots or heals toward `dir`: the part of his animation, and
    /// how many ticks it takes.
    pub fn attack_frames(&self, tribe: u8, stype: u16, part: &str, dir: u8) -> (u16, u32) {
        let (p, frames) = self.part_frames(tribe, part, dir);
        let shoots = (32..=34).contains(&crate::folk::moves_like(stype)) && part.ends_with("_SHOOT");
        let frames = if self.tweaks.archers_alike && shoots { SHOT } else { frames };
        (p, self.numbers().attack_ticks(stype, frames))
    }

    /// Frame count of a unit's animation part toward direction `dir`.
    pub fn part_frames(&self, tribe: u8, part: &str, dir: u8) -> (u16, u32) {
        let rules = self.rules();
        let p = rules.names().g(part);
        (p.max(0) as u16, rules.frames(tribe, p, dir as i32).max(1))
    }

    pub fn settler_ref(&self, id: Id) -> Option<&Settler> {
        self.entities.settler(id)
    }
}
