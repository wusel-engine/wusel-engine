//! Computer players. Everything lives in `Game::ai` (serialized, part of
//! the state hash); the AI runs inside the deterministic tick on every
//! peer, draws its random numbers from the state of the match and acts through ordinary player
//! `Command`s (queued and applied at the start of the next tick, like
//! network commands, so all validation applies).
//!
//! * `mod.rs`: player AIs, script variables, difficulty, tick entry, the AI
//!   resource map, the per-player census.
//! * `desk.rs`: how all of them think at the same time.
//! * `eco.rs`: economic AI: schedule, managers, planner, sites.
//! * `hands.rs`: tools, diggers and builders.
//! * `dark.rs`: the economy of the Dark Tribe.
//! * `steer.rs`: orders to a computer player from outside.
//! * `grudge.rs`: who has done something to it.
//! * `mil.rs`: military AI: evaluations, squads, recruitment, attack.
//! * `priests.rs`: priests and their spells.
//! * `tribe.rs`: the Dark Tribe of campaign maps, in place of both.

mod at_work;
mod border;
mod campaign;
mod clearing;
pub mod dark;
mod desk;
pub mod eco;
mod forts;
pub(crate) mod grudge;
mod ground;
mod growth;
mod hands;
mod homes;
mod land;
pub mod mil;
mod needs;
mod open_woods;
mod poor;
mod priests;
pub mod script_squads;
mod seats;
mod skill;
pub mod steer;
mod store;
mod supply;
mod there;
pub mod tribe;

use crate::entity::{Entity, Id, Kind, PileRole, Settler};
use crate::game::{Command, Game};
use crate::grid::Pos;
use crate::ids::good;
use crate::military::{Unit, bt};
use serde::{Deserialize, Serialize};

/// Square size in cells (conventions).
pub const SQ: i32 = 16;

/// `P(p) = floor(p·65536/100)`.
pub const fn pct(p: u32) -> u32 {
    p * 65536 / 100
}

/// Script variables: index constants.
pub mod var {
    pub const ATTACK_MODE: usize = 0;
    pub const ATTACK_DELAY: usize = 1;
    pub const ATTACK_CHANCE_PARTIAL: usize = 2;
    pub const ATTACK_THRESHOLD_PARTIAL: usize = 3;
    pub const ATTACK_THRESHOLD_TOTAL: usize = 4;
    pub const SOLDIER_LIMIT_ABSOLUTE: usize = 5;
    pub const SOLDIER_LIMIT_RELATIVE: usize = 6;
    pub const MAGIC_MODE: usize = 8;
    pub const SPELL_MASK: usize = 9;
    pub const DT_MAX_FARMS_BASE: usize = 12;
    pub const DT_MAX_FARMS_PER_HOUR: usize = 13;
    pub const USE_PIONEERS: usize = 18;
    pub const DT_MANAKOPTER_HALL_DELAY: usize = 19;
    pub const DT_MANAKOPTER_DELAY: usize = 20;
    pub const DT_ATTACK_CHECK_DELAY: usize = 22;
    /// Ours: savegames from before end here.
    pub const SOLDIER_LIMIT_IN_PEACE: usize = 23;
    pub const COUNT: usize = 24;
}

/// (name, min, max, defaults for levels 1/2/3) of the variables.
pub const VARS: [(&str, i32, i32, [i32; 3]); var::COUNT] = [
    ("AttackMode", 0, 3, [2, 2, 2]),
    ("AttackDelay", 1, 600, [75, 45, 30]),
    ("AttackChancePartial", 1, 20, [20, 20, 20]),
    ("AttackThresholdPartial", 1, 1000, [175, 175, 175]),
    ("AttackThresholdTotal", 1, 1000, [225, 225, 225]),
    ("SoldierLimitAbsolute", 0, 10000, [250, 500, 0]),
    ("SoldierLimitRelative", 0, 1000, [200, 250, 0]),
    ("WarmachineMode", 0, 99, [0, 0, 0]),
    ("MagicMode", 0, 99, [0, 0, 0]),
    ("SpellMask", 0, 255, [127, 255, 255]),
    ("SpellFlags", 0, i32::MAX, [0, 0, 0]),
    ("DTManaPerSphere", 1, 1000, [2, 6, 8]),
    ("DTMaxFarmsBase", 0, 1000, [3, 5, 0]),
    ("DTMaxFarmsPerHour", 0, 1000, [12, 15, 0]),
    ("DTExtraManaBaseAmount", 0, 1000, [1, 2, 3]),
    ("DTExtraManaAmountPerFarm2", 0, 1000, [1, 2, 3]),
    ("DTExtraManaDelay", 1, 1000, [60, 60, 60]),
    ("DTExtraManaLimit", 0, 10000, [100, 200, 0]),
    ("UsePioneers", 0, 2, [1, 2, 2]),
    ("DTManakopterHallDelay", 0, 3600, [240, 120, 60]),
    ("DTManakopterDelay", 0, 3600, [600, 300, 150]),
    ("DTManakopterLimit", 1, 1, [1, 1, 1]),
    ("DTAttackCheckDelay", 1, 1000, [10, 5, 1]),
    ("SoldierLimitInPeace", 0, 10000, [0, 0, 0]),
];

/// Highest difficulty level (the game assigns 1 and 2; 3 = "hard"
/// exists in the variable tables and the Lua constants).
pub const MAX_LEVEL: u8 = 3;

/// Per-player AI: difficulty, variables and the economic/military parts.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlayerAi {
    /// 0 = human (no AI), 1..3 difficulty.
    pub level: u8,
    /// Script variables per difficulty, clamped to their ranges.
    pub vars: Vec<[i32; 3]>,
    /// Flag word (bit 0 pauses the economy AI).
    pub flags: u32,
    /// Base position (ensign of the castle / first tower, or the start).
    pub base: Pos,
    pub census: Census,
    pub eco: Option<eco::EcoAi>,
    pub mil: Option<mil::MilAi>,
    /// The Dark Tribe has this one instead of the two.
    pub tribe: Option<tribe::TribeAi>,
    /// How somebody wants it to play (`Command::SteerAi`).
    pub steer: Option<steer::Steer>,
    /// Squares its people have seen; only kept if it may know no others.
    pub seen: Vec<bool>,
    /// Economy of the Dark Tribe, instead of `eco`.
    pub dark: Option<dark::DarkAi>,
    /// It plays as the original's did, whatever is agreed on for the others.
    pub classic: bool,
    /// What it holds against whom, by player (`grudge.rs`), and how much it puts up with (0: as usual).
    pub wrongs: Vec<(u8, u16)>,
    pub patience: u16,
    /// Of a tribe that grows better without what only a plan can use (`skill.rs`). Noted when it begins: whoever
    /// began before there was this plays on as it did.
    pub plain: bool,
    /// Other values than those of its level (`try_out`).
    #[serde(skip)]
    trial: Option<skill::Skill>,
}

/// The Mayans and the Trojans, see [`PlayerAi::plain`].
const PLAIN: [u8; 2] = [2, 4];

impl PlayerAi {
    fn new() -> Self {
        PlayerAi {
            vars: VARS.iter().map(|v| v.3).collect(),
            ..Default::default()
        }
    }

    /// The variables that are not there yet: all of one that has never played, and of older savegames those that came later.
    fn complete_vars(&mut self) {
        let has = self.vars.len().min(var::COUNT);
        self.vars.extend(VARS[has..].iter().map(|v| v.3));
    }

    /// Active value of variable `i` (level 0 → 0).
    pub fn var(&self, i: usize) -> i32 {
        if self.level == 0 {
            return 0;
        }
        if let Some(s) = self.steer.as_ref().and_then(|s| s.vars.iter().find(|v| usize::from(v.0) == i)) {
            return s.1;
        }
        self.vars
            .get(i)
            .map_or(0, |v| v[(self.level.min(MAX_LEVEL) - 1) as usize])
    }
}

/// Player evaluation, per player.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Eval {
    /// Σ weights of present swordsmen, bowmen, specialists, leaders.
    pub fighters: i32,
    /// Present units incl. priests.
    pub units: i32,
    pub swordsmen: i32,
    pub bowmen: i32,
    pub specialists: i32,
    pub leaders: i32,
    /// Weapons in stock (swords, bows, race weapon).
    pub weapons: i32,
    /// Towers weighted small 1, big 2, castle 4.
    pub towers: i32,
}

/// Statistics of one 16×16 square.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SqStat {
    /// Amounts of the 8 resource kinds (index = resource nibble >> 4:
    /// fish, coal, iron, gold, sulfur, mine stone, surface stones, trees).
    pub res: [u16; 8],
    /// Cells per ground class (ground >> 4).
    pub ground: [u16; 16],
    /// Cells per owner (0: nobody), of those who have any here, by number.
    pub owners: Vec<(u8, u16)>,
}

impl SqStat {
    fn add_owned(&mut self, (owner, cells): (u8, u16)) {
        if cells > 0 {
            match self.owners.binary_search_by_key(&owner, |o| o.0) {
                Ok(at) => self.owners[at].1 += cells,
                Err(at) => self.owners.insert(at, (owner, cells)),
            }
        }
    }

    /// Cells that belong to a player.
    pub fn owned_by(&self, player: impl Into<usize>) -> u16 {
        let player = player.into();
        self.owners.iter().find(|o| usize::from(o.0) == player).map_or(0, |o| o.1)
    }

    /// Whose land is here, without nobody's.
    pub fn owners(&self) -> impl Iterator<Item = u8> + '_ {
        self.owners.iter().map(|o| o.0).filter(|&o| o != 0)
    }
}

/// AI resource map: per-square statistics refreshed in slices.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResMap {
    /// Squares across and down.
    pub w: i32,
    pub h: i32,
    pub sq: Vec<SqStat>,
    pub cursor: u32,
    /// See [`ResMap::owned`]; made from `sq` when somebody asks, and thrown away when an owner changes in it.
    #[serde(skip)]
    owned: std::sync::OnceLock<Vec<Vec<(i32, i32)>>>,
}

impl ResMap {
    pub fn get(&self, sx: i32, sy: i32) -> Option<&SqStat> {
        if sx < 0 || sy < 0 || sx >= self.w || sy >= self.h {
            return None;
        }
        self.sq.get((sy * self.w + sx) as usize)
    }

    /// The squares in which some of the land is a player's (0: nobody's), row by row. (Every computer player asks
    /// for its own several times in a tick: nobody goes through the squares of all the others for that.)
    pub fn owned(&self, player: impl Into<usize>) -> &[(i32, i32)] {
        let all = self.owned.get_or_init(|| {
            let mut all: Vec<Vec<(i32, i32)>> = Vec::new();
            for (i, s) in (0..).zip(&self.sq) {
                for o in s.owners.iter().filter(|o| o.1 > 0) {
                    let owner = usize::from(o.0);
                    if all.len() <= owner {
                        all.resize_with(owner + 1, Vec::new);
                    }
                    all[owner].push((i % self.w, i / self.w));
                }
            }
            all
        });
        all.get(player.into()).map(Vec::as_slice).unwrap_or_default()
    }

    /// What a square is like now.
    fn set(&mut self, at: usize, now: SqStat) {
        if self.sq[at].owners != now.owners {
            self.owned.take();
        }
        self.sq[at] = now;
    }

    /// Resource `kind` (0..7) in the square and its 8 neighbours.
    pub fn res_around(&self, sx: i32, sy: i32, kind: usize, r: i32) -> u32 {
        let mut s = 0;
        for dy in -r..=r {
            for dx in -r..=r {
                if let Some(q) = self.get(sx + dx, sy + dy) {
                    s += q.res[kind] as u32;
                }
            }
        }
        s
    }
}

/// One own building or site (census).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bld {
    pub id: Id,
    pub uid: u32,
    pub btype: u16,
    pub pos: Pos,
    /// Finished.
    pub built: bool,
    /// Construction progress in % (100 when built).
    pub progress: u8,
    pub working: bool,
    /// Worker inside (or no worker needed).
    pub manned: bool,
}

/// The player's own buildings, settlers and stock, refreshed every 16
/// ticks (and after the AI bound a new site).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Census {
    pub tick: u32,
    pub dirty: bool,
    pub buildings: Vec<Bld>,
    /// Settlers per type.
    pub settlers: Vec<u32>,
    /// Goods in own piles that are free stock (storage, ground, production
    /// outputs), per good.
    pub stock: Vec<u32>,
    /// Occupied military buildings (id, uid).
    pub occupied: Vec<(Id, u32)>,
}

impl Census {
    /// A pile whose goods are there for everybody.
    fn counts(role: PileRole) -> bool {
        use PileRole::{Anywhere, Production, Storage, Trade};
        matches!(role, Storage | Anywhere | Trade | Production)
    }

    pub fn count(&self, btype: u16) -> usize {
        self.buildings.iter().filter(|b| b.btype == btype).count()
    }

    pub fn built(&self, btype: u16) -> usize {
        self.buildings
            .iter()
            .filter(|b| b.btype == btype && b.built)
            .count()
    }

    pub fn settlers(&self, stype: u16) -> u32 {
        self.settlers.get(stype as usize).copied().unwrap_or(0)
    }

    pub fn stock(&self, g: u8) -> u32 {
        self.stock.get(g as usize).copied().unwrap_or(0)
    }

    pub fn sites(&self) -> usize {
        self.buildings.iter().filter(|b| !b.built).count()
    }
}

/// All AI state of a game.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Ai {
    /// Index = player − 1.
    pub players: Vec<PlayerAi>,
    pub res: ResMap,
    /// Commands issued by AI players, applied at the start of the next
    /// tick.
    pub queue: Vec<(u8, Command)>,
    /// Player evaluation, index = player − 1.
    pub eval: Vec<Eval>,
    pub eval_next: u32,
    pub eval_player: u8,
    /// Global economy-AI flag word: 16 except early campaign maps.
    pub eco_flags: u32,
    /// `AI.NewSquad`: script units, suicide squads, ship orders.
    #[serde(default)]
    pub script: script_squads::ScriptSquads,
    /// See [`mil::MilAi::units`].
    #[serde(skip)]
    units: std::sync::OnceLock<std::sync::Arc<there::UnitsThere>>,
    /// Everybody's towers by owner, as long as the computer players think; see [`Game::ai_towers`].
    #[serde(skip)]
    towers: Option<Vec<Vec<Id>>>,
    /// See [`Game::set_guest_army`]; index = player − 1.
    #[serde(skip)]
    pub(crate) guest_armies: Vec<(i32, i32)>,
}

impl Ai {
    /// The units may stand elsewhere now. Whatever comes between two calls is the same on all
    /// machines, also on one that has just loaded the match: nothing is kept from tick to tick.
    pub(crate) fn units_moved(&mut self) {
        self.units.take();
    }

    pub fn active(&self) -> bool {
        self.players.iter().any(|p| p.level > 0)
    }
}

impl Game {
    /// Difficulty level of a player's AI (0 = human).
    pub fn ai_level(&self, player: u8) -> u8 {
        self.ai
            .players
            .get(player.wrapping_sub(1) as usize)
            .map_or(0, |p| p.level)
    }

    /// Make `player` computer-controlled with difficulty `level` 1..3, or
    /// human again with level 0. Usable at setup time and through
    /// `Command::SetAi` (host only) during the game.
    pub fn set_ai(&mut self, player: u8, level: u8) {
        if player == 0 || player as usize > self.players.len() {
            return;
        }
        let level = level.min(MAX_LEVEL);
        let n = self.players.len();
        if self.ai.players.len() < n {
            self.ai.players.resize_with(n, PlayerAi::new);
        }
        if self.ai.eval.len() < n {
            self.ai.eval.resize_with(n, Eval::default);
        }
        if self.ai.eco_flags == 0 {
            self.ai.eco_flags = 0x10;
        }
        let i = player as usize - 1;
        self.ai.players[i].complete_vars();
        if level == 0 {
            let p = &mut self.ai.players[i];
            p.level = 0;
            p.eco = None;
            p.mil = None;
            p.dark = None;
            p.tribe = None;
            p.steer = None;
            p.seen = Vec::new();
            p.wrongs = Vec::new();
            return;
        }
        let was = self.ai.players[i].level;
        if self.ai.res.sq.is_empty() {
            self.ai_resmap_full();
        }
        self.ai.players[i].level = level;
        if was == 0 {
            let mut pa = std::mem::take(&mut self.ai.players[i]);
            pa.plain = PLAIN.contains(&self.tribe_of(player));
            pa.base = self.ai_pick_base(player).unwrap_or(self.players[i].start);
            self.ai_census(player, &mut pa.census);
            if self.dark_playable(player) {
                dark::patience(&mut pa);
                pa.dark = Some(dark::DarkAi::new(self, player));
                pa.mil = Some(self.ai_at_desk(|g| mil::MilAi::new(g, player)));
            } else if self.tribe_of(player) == crate::military::DARK_TRIBE {
                pa.tribe = Some(tribe::TribeAi::new(self, &pa));
            } else {
                pa.eco = Some(self.ai_at_desk(|g| eco::EcoAi::new(g, player, &pa)));
                pa.mil = Some(self.ai_at_desk(|g| mil::MilAi::new(g, player)));
            }
            self.ai.players[i] = pa;
            for p in 1..=n as u8 {
                self.ai_evaluate(p);
            }
        }
    }

    /// The computer player of a place plays as the original's did, or does not. Before it begins.
    pub fn set_ai_classic(&mut self, player: u8, classic: bool) {
        let n = self.players.len();
        if self.ai.players.len() < n {
            self.ai.players.resize_with(n, PlayerAi::new);
        }
        if let Some(p) = usize::from(player).checked_sub(1).and_then(|i| self.ai.players.get_mut(i)) {
            p.classic = classic;
        }
    }

    /// In older savegames nobody had noted how much a computer player puts up with: the peaceful ones
    /// are those who attack nobody by themselves.
    pub(crate) fn peaceful_ones_are_patient(&mut self) {
        let peaceful = |p: &&mut PlayerAi| p.vars.get(var::ATTACK_MODE) == Some(&[0; 3]);
        self.ai.players.iter_mut().filter(peaceful).for_each(|p| p.patience = grudge::LATE);
    }

    /// The computer player never sends its army out, or sends it early and against almost anybody.
    /// Once, when the match begins; it is kept in the variables that the maps' scripts know.
    pub fn set_ai_temper(&mut self, player: u8, aggressive: bool) {
        let n = self.players.len();
        if self.ai.players.len() < n {
            self.ai.players.resize_with(n, PlayerAi::new);
        }
        let Some(p) = usize::from(player).checked_sub(1).and_then(|i| self.ai.players.get_mut(i)) else {
            return;
        };
        p.complete_vars();
        p.patience = if aggressive { grudge::SOON } else { grudge::LATE };
        if !aggressive {
            p.vars[var::ATTACK_MODE] = [0; 3];
            return;
        }
        for (k, percent) in [
            (var::ATTACK_DELAY, grudge::EAGER),
            (var::ATTACK_THRESHOLD_PARTIAL, 65),
            (var::ATTACK_THRESHOLD_TOTAL, 65),
            (var::DT_ATTACK_CHECK_DELAY, 50),
        ] {
            p.vars[k] = p.vars[k].map(|v| (v * percent / 100).max(VARS[k].1));
        }
    }

    /// A computer player of the hard level has no more soldiers than this until the peace everybody agreed on is over (0: as many as
    /// it can). Once, when the match begins, like its temper.
    pub fn set_ai_soldier_limit(&mut self, player: u8, most: u16) {
        if player > 0 {
            self.ai_set_var(player, VARS[var::SOLDIER_LIMIT_IN_PEACE].0, [0, 0, most.into()]);
        }
    }

    /// That limit, as long as it counts.
    pub(crate) fn ai_soldier_limit(&self, player: u8) -> Option<usize> {
        let p = self.ai.players.get(usize::from(player).wrapping_sub(1))?;
        usize::try_from(p.var(var::SOLDIER_LIMIT_IN_PEACE)).ok().filter(|n| *n > 0 && self.peace())
    }

    /// It has all the soldiers it may have for now, with those on their way to the barracks. (One more comes when
    /// all of them sit in towers: otherwise nobody could go into the next one, and its land would not grow.)
    pub(crate) fn ai_has_its_soldiers(&self, player: u8) -> bool {
        self.ai_soldier_limit(player).is_some_and(|most| {
            let (all, free) = self.ai_soldiers(player);
            all >= most && free > 0
        })
    }

    /// And its smiths have made the weapons for those it still may have: with a heap of them it would have twice as many soldiers
    /// a minute after the peace.
    pub(crate) fn ai_has_its_weapons(&self, player: u8) -> bool {
        self.ai_soldier_limit(player).is_some_and(|most| {
            let special = crate::production::special_weapon(self.tribe_of(player));
            let is_weapon = |k: u8| [good::SWORD, good::BOW].contains(&k) || Some(k) == special;
            let weapons = self.entities.of(player).filter(|e| e.alive).map(|e| match &e.kind {
                Kind::Pile(p) if is_weapon(p.good) => usize::from(p.amount),
                _ => 0,
            });
            let (all, free) = self.ai_soldiers(player);
            all + weapons.sum::<usize>() >= most + usize::from(free == 0)
        })
    }

    /// Soldiers of a player with those who are to become some, and how many of them are in no building.
    fn ai_soldiers(&self, player: u8) -> (usize, usize) {
        let fights = |(_, u, s): &(&Entity, &Unit, &Settler)| u.recruit.is_some() || mil::weight(s.stype) > 0;
        self.units_of(player).filter(fights).fold((0, 0), |(all, free), (_, u, _)| (all + 1, free + usize::from(!u.inside)))
    }

    /// Set a script variable (`AI.SetPlayerVar`) for levels 1/2/3;
    /// `player` 0 = all players. Unknown names are ignored.
    pub fn ai_set_var(&mut self, player: u8, name: &str, values: [i32; 3]) {
        let Some(k) = VARS.iter().position(|v| v.0.eq_ignore_ascii_case(name)) else {
            return;
        };
        let n = self.players.len();
        if self.ai.players.len() < n {
            self.ai.players.resize_with(n, PlayerAi::new);
        }
        let (lo, hi) = (VARS[k].1, VARS[k].2);
        for (i, p) in self.ai.players.iter_mut().enumerate() {
            if player == 0 || i + 1 == player as usize {
                p.complete_vars();
                for l in 0..3 {
                    p.vars[k][l] = values[l].clamp(lo, hi);
                }
            }
        }
    }

    /// Enable the AI for the computer slots of the game set-up: slot
    /// type 2 → level 1, type 3 → level 2.
    pub fn ai_init_from_setup(&mut self) {
        let kinds: Vec<u8> = self.script.setup.slots.iter().map(|s| s.kind).collect();
        for (i, k) in kinds.into_iter().enumerate() {
            if (2..=3).contains(&k) && i < self.players.len() {
                self.set_ai(i as u8 + 1, k - 1);
            }
        }
    }

    /// Script `AI.AttackNow`: attack `target` (0 = any enemy) with at most
    /// `n` squads, without strength check.
    pub fn ai_attack_now(&mut self, player: u8, target: u8, n: u32) {
        let i = player as usize - 1;
        if self.ai.players.get(i).is_none_or(|p| p.level == 0) {
            return;
        }
        let mut pa = std::mem::take(&mut self.ai.players[i]);
        if let Some(mut m) = pa.mil.take() {
            self.ai_at_desk(|g| m.attack_now(g, player, &pa, target, n));
            pa.mil = Some(m);
        }
        if let Some(t) = &mut pa.tribe {
            t.attack_now(self, player, target, n);
        }
        self.ai.players[i] = pa;
    }

    /// `Command::AiAttack`.
    pub(crate) fn ai_attack_order(&mut self, player: u8, target: u8, squads: u8) {
        if player == 0 {
            return;
        }
        if squads > 0 {
            return self.ai_attack_now(player, target, squads.into());
        }
        let i = usize::from(player) - 1;
        if let Some(mut m) = self.ai.players.get_mut(i).and_then(|p| p.mil.take()) {
            if m.attack.state != 0 {
                self.ai_at_desk(|g| m.all_home(g, player));
            }
            self.ai.players[i].mil = Some(m);
        }
    }

    /// Script `AI.SetFlagBits` / `AI.ClearFlagBits`.
    pub fn ai_flag_bits(&mut self, player: u8, set: u32, clear: u32) {
        let n = self.players.len();
        if self.ai.players.len() < n {
            self.ai.players.resize_with(n, PlayerAi::new);
        }
        if let Some(p) = self.ai.players.get_mut(player as usize - 1) {
            p.flags = (p.flags | set) & !clear;
        }
    }

    /// Queue a command of an AI player (applied next tick).
    pub(crate) fn ai_cmd(&mut self, player: u8, cmd: Command) {
        self.ai.queue.push((player, cmd));
    }

    /// AI update, step 2 of the tick.
    pub(crate) fn ai_update(&mut self) {
        self.ai.units_moved();
        self.script_squads_tick();
        if !self.ai.active() {
            return;
        }
        self.ai_resmap_slice();
        // player evaluation: one player every 15 ticks, more at once if there are more than eight
        self.ai_forgets();
        if self.tick >= self.ai.eval_next {
            self.ai.eval_next = self.tick + 15;
            let n = self.players.len() as u8;
            for _ in 0..n.div_ceil(8) {
                let p = self.ai.eval_player % n + 1;
                self.ai.eval_player = p;
                self.ai_evaluate(p);
            }
        }
        let (mut thinkers, mut tribes) = (Vec::new(), Vec::new());
        for i in 0..self.ai.players.len() {
            let player = i as u8 + 1;
            let off = self.script.ai_off.get(usize::from(player)).copied().unwrap_or(false);
            if self.ai.players[i].level == 0 || off || self.defeated(player) {
                continue;
            }
            let notes = &self.ai.players[i];
            // (a game saved before the Dark Tribe had a leader of its own has none)
            let led = notes.tribe.is_some() || notes.dark.is_none() && self.tribe_of(player) == crate::military::DARK_TRIBE;
            if led { tribes.push(player) } else { thinkers.push((player, std::mem::take(&mut self.ai.players[i]))) }
        }
        self.ai_think(thinkers);
        // the Dark Tribe of campaign maps, of which there is one, does things itself
        for player in tribes {
            let i = usize::from(player) - 1;
            if self.tick % 64 == i as u32 % 64 && self.ai.players[i].blind() {
                self.ai_look_around(player);
            }
            let mut pa = std::mem::take(&mut self.ai.players[i]);
            if pa.census.dirty || (self.tick + 2 * i as u32) % 16 == 0 {
                self.ai_census(player, &mut pa.census);
            }
            let mut t = pa.tribe.take().unwrap_or_else(|| {
                pa.mil = None;
                tribe::TribeAi::new(self, &pa)
            });
            t.execute(self, player, &mut pa);
            pa.tribe = Some(t);
            self.ai.players[i] = pa;
        }
    }

    /// Base position: the ensign of the first castle, else big tower,
    /// else small tower.
    pub(crate) fn ai_pick_base(&self, player: u8) -> Option<Pos> {
        if self.dark_full(player) {
            let seats = self.dark_seats(player);
            let seat = seats.iter().min_by_key(|s| (s.1 != crate::dark::bt::DARK_TEMPLE, s.0));
            return seat.and_then(|s| self.ai_before(s.0));
        }
        for t in [bt::CASTLE, bt::BIG_TOWER, bt::SMALL_TOWER] {
            for e in self.entities.of(player) {
                if e.owner != player || !e.alive {
                    continue;
                }
                if let Kind::Building(b) = &e.kind {
                    if b.btype == t && b.site.is_none() {
                        let info = info(self, e.tribe, t)?;
                        return Some(e.pos.offset(info.flag.0, info.flag.1));
                    }
                }
            }
        }
        None
    }

    /// The units of a player in the order of their numbers. (With hundreds of players nobody may go
    /// through everybody's for each of them.)
    pub(crate) fn units_of(&self, player: u8) -> impl Iterator<Item = (&Entity, &Unit, &Settler)> {
        self.entities.of(player).filter(|e| e.alive).filter_map(|e| {
            let Kind::Settler(s) = &e.kind else { return None };
            let u = self.mil.units.get(&e.id).filter(|u| u.uid == e.uid)?;
            Some((e, u, s))
        })
    }

    /// Player evaluation.
    pub(crate) fn ai_evaluate(&mut self, p: u8) {
        use crate::military::{level, warrior_type, wt};
        let mut ev = Eval::default();
        for (_, u, s) in self.units_of(p) {
            if u.recruit.is_some() {
                continue;
            }
            // (with what a Dark Tribe has learned)
            let l = level(s.stype) as i32 + i32::from(self.dark_level(p, s.stype)) - 1;
            ev.units += 1;
            match warrior_type(s.stype) {
                wt::SWORD => {
                    ev.swordsmen += 1;
                    ev.fighters += 1 + l;
                }
                wt::BOW => {
                    ev.bowmen += 1;
                    ev.fighters += 1 + l;
                }
                wt::SPECIAL => {
                    ev.specialists += 1;
                    ev.fighters += 2 + l;
                }
                wt::LEADER => {
                    ev.leaders += 1;
                    ev.fighters += 10;
                }
                _ => {}
            }
        }
        let special = crate::production::special_weapon(self.tribe_of(p));
        for e in self.entities.of(p) {
            if e.owner != p || !e.alive {
                continue;
            }
            match &e.kind {
                Kind::Pile(pl)
                    if pl.role != PileRole::Site
                        && (pl.good == good::SWORD
                            || pl.good == good::BOW
                            || Some(pl.good) == special) =>
                {
                    ev.weapons += pl.amount as i32;
                }
                Kind::Building(b) if b.site.is_none() => {
                    ev.towers += match b.btype {
                        bt::SMALL_TOWER => 1,
                        bt::BIG_TOWER => 2,
                        bt::CASTLE => 4,
                        _ => 0,
                    };
                }
                _ => {}
            }
        }
        // of a guest only those are here who are near an enemy
        if let Some(&(soldiers, fighters)) = self.ai.guest_armies.get(p as usize - 1) {
            ev.units = ev.units.max(soldiers);
            ev.fighters = ev.fighters.max(fighters);
        }
        if let Some(slot) = self.ai.eval.get_mut(p as usize - 1) {
            *slot = ev;
        }
    }

    /// Refresh the census of a player.
    pub(crate) fn ai_census(&self, player: u8, c: &mut Census) {
        c.tick = self.tick;
        c.dirty = false;
        c.buildings.clear();
        c.settlers = vec![0; crate::numbers::SETTLERS];
        c.stock = vec![0; good::COUNT];
        c.occupied.clear();
        for e in self.entities.of(player) {
            if e.owner != player || !e.alive {
                continue;
            }
            match &e.kind {
                Kind::Building(b) => {
                    let (built, progress) = match &b.site {
                        None => (true, 100),
                        Some(s) => {
                            let p = if s.work_total == 0 {
                                0
                            } else {
                                (s.work_done * 100 / s.work_total).min(99)
                            };
                            (false, p as u8)
                        }
                    };
                    let needs_worker =
                        info(self, e.tribe, b.btype).is_some_and(|i| i.inhabitant > 0);
                    c.buildings.push(Bld {
                        id: e.id,
                        uid: e.uid,
                        btype: b.btype,
                        pos: e.pos,
                        built,
                        progress,
                        working: b.working,
                        manned: built && (!needs_worker || b.worker_inside),
                    });
                    if bt::is_tower(b.btype)
                        && self
                            .mil
                            .towers
                            .get(&e.id)
                            .is_some_and(|t| t.uid == e.uid && t.occupied)
                    {
                        c.occupied.push((e.id, e.uid));
                    }
                }
                Kind::Settler(s) => {
                    if let Some(n) = c.settlers.get_mut(s.stype as usize) {
                        *n += 1;
                    }
                }
                Kind::Pile(p) => {
                    if Census::counts(p.role) {
                        if let Some(n) = c.stock.get_mut(p.good as usize) {
                            *n += p.available() as u32;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn ai_square_stat(&self, sx: i32, sy: i32) -> SqStat {
        let w = &self.world;
        let mut s = SqStat::default();
        for y in sy * SQ..(sy * SQ + SQ).min(w.h) {
            let mut i = (y * w.w + sx * SQ) as usize;
            let end = (y * w.w + (sx * SQ + SQ).min(w.w)) as usize;
            while i < end {
                let (resource, ground, owner) = (w.resource.rest(i), w.ground.rest(i), w.owner.rest(i));
                let n = resource.len().min(end - i);
                // (mostly there is nothing in a whole row, and it is all of one kind and owner)
                if alike(&resource[..n], 0xFF) != Some(0) {
                    for (i, &r) in (i..).zip(&resource[..n]) {
                        let k = (r >> 4) as usize;
                        if r & 15 != 0 && k < 8 {
                            s.res[k] = s.res[k].saturating_add((r & 15) as u16);
                        }
                        // (what stands above ore)
                        let above = if k < 6 { self.stands_at(i) } else { 0 };
                        if above != 0 {
                            let k = usize::from(above >> 4);
                            s.res[k] = s.res[k].saturating_add(u16::from(above & 15));
                        }
                    }
                }
                match alike(&ground[..n], 0xF0) {
                    Some(g) => s.ground[usize::from(g >> 4)] += n as u16,
                    None => ground[..n].iter().for_each(|g| s.ground[usize::from(g >> 4)] += 1),
                }
                owner[..n].chunk_by(|a, b| a == b).for_each(|o| s.add_owned((o[0], o.len() as u16)));
                i += n;
            }
        }
        s
    }

    pub(crate) fn ai_resmap_full(&mut self) {
        let (w, h) = self.world.squares(SQ);
        let mut sq = Vec::with_capacity((w * h) as usize);
        for sy in 0..h {
            for sx in 0..w {
                sq.push(self.ai_square_stat(sx, sy));
            }
        }
        self.ai.res = ResMap { w, h, sq, ..ResMap::default() };
    }

    /// `ceil(squares/48)` squares per tick.
    fn ai_resmap_slice(&mut self) {
        let n = self.ai.res.w;
        let total = (n * self.ai.res.h) as u32;
        if total == 0 {
            return;
        }
        for _ in 0..total.div_ceil(48) {
            let c = self.ai.res.cursor % total;
            let st = self.ai_square_stat(c as i32 % n, c as i32 / n);
            self.ai.res.set(c as usize, st);
            self.ai.res.cursor = (c + 1) % total;
        }
    }
}

/// What all of these bytes are, as far as `mask` looks at them, if it is the same.
#[inline]
fn alike(row: &[u8], mask: u8) -> Option<u8> {
    let first = *row.first()?;
    (row.iter().fold(0, |d, b| d | (b ^ first)) & mask == 0).then_some(first & mask)
}

/// Building info by reference (`Game::building_info` clones).
pub(crate) fn info(g: &Game, tribe: u8, btype: u16) -> Option<&wusel_formats::gamedata::BuildingInfo> {
    g.rules
        .as_ref()?
        .data
        .buildings
        .get(tribe as usize)?
        .get(&(btype as i32))
}

/// Flag (or door) cell of a building, without cloning its info.
pub(crate) fn building_offset(g: &Game, id: Id, door: bool) -> Option<Pos> {
    let e = g.entities.get(id)?;
    let b = g.entities.building(id)?;
    let i = info(g, e.tribe, b.btype)?;
    let o = if door { i.door } else { i.flag };
    Some(e.pos.offset(o.0, o.1))
}

/// Centre cell of a square.
pub fn sq_center(sx: i32, sy: i32) -> Pos {
    Pos::new(sx * SQ + SQ / 2, sy * SQ + SQ / 2)
}

/// Square of a cell.
pub fn sq_of(p: Pos) -> (i32, i32) {
    (p.x.div_euclid(SQ), p.y.div_euclid(SQ))
}
