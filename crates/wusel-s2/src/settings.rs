// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Settings of a match and the optional rules.
//!
//! [`Options`] holds every add-on of Return to the Roots that changes the rules, each under
//! its own name. `Options::default()` is **Vanilla**: the behaviour of the original game.
//! Return to the Roots starts with the same values except for the [`Pace`].

use crate::data::{BuildingType, Good, Job, Nation, RANKS};
use crate::first::Level;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StartWares {
    VeryLow,
    Low,
    #[default]
    Normal,
    Alot,
}

/// What a player sees of the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Exploration {
    /// Everything, always.
    Disabled,
    /// What was seen once stays visible.
    Classic,
    /// What nobody sees at the moment is shown as it was.
    #[default]
    FogOfWar,
    /// Like fog of war, but the whole map is known from the start.
    FogOfWarExplored,
}

/// When the match is won.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Objective {
    #[default]
    None,
    /// Own three quarters of the settled land.
    ConquerThreeQuarters,
    /// Own all settled land.
    TotalDomination,
    /// The missions of the first game: more than 74 % of the land and of the military strength.
    Superiority,
    /// A training game of the first game: everybody plays alone.
    Task(Task),
    /// To have most of seven kinds of goods after so many minutes, see
    /// [`contest`](crate::contest). 0: without end, for the comparison only.
    Economy { minutes: u16 },
}

/// What is to be done in a training game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "MissionTask")]
pub enum Task {
    /// One military building of each size.
    Fortresses,
    BoardsAndStones,
    FishMeatAndBread,
    SteelAndGold,
    WeaponsAndTools,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GoldDeposits {
    #[default]
    Keep,
    Remove,
    ToIronOre,
    ToCoal,
    ToGranite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Water {
    /// Wells never run dry.
    #[default]
    Inexhaustible,
    /// The same, and there is water under every node.
    Everywhere,
    Exhaustible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MineBehavior {
    #[default]
    Default,
    Inexhaustible,
    /// The less is left, the more often the miner finds nothing.
    SlowExhaustion,
    WorksEverywhere,
    /// Two of three times the miner takes something out of the ground, so that it lasts half as
    /// long again.
    LastsHalfLonger,
    Lasts2,
    Lasts3,
    Lasts4,
}

impl MineBehavior {
    /// In how many of how many times a miner takes something out of the ground, if that is left
    /// to chance.
    pub(crate) fn takes(self) -> Option<(u32, u32)> {
        match self {
            Self::LastsHalfLonger => Some((2, 3)),
            Self::Lasts2 => Some((1, 2)),
            Self::Lasts3 => Some((1, 3)),
            Self::Lasts4 => Some((1, 4)),
            Self::Default | Self::Inexhaustible | Self::SlowExhaustion | Self::WorksEverywhere => None,
        }
    }
}

/// Whose statistics a player sees beside his own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Comparison {
    #[default]
    Everybody,
    Allies,
    Nobody,
}

/// What a mine gives when [`MineBehavior::SlowExhaustion`] finds nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MineFallback {
    #[default]
    Nothing,
    Granite25,
    Granite50,
    Granite100,
    LowerGrade,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SeaAttack {
    /// Enemy harbours do not stand in the way.
    Free,
    /// Not where an enemy harbour is.
    HarborsBlock,
    #[default]
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OnCapture {
    #[default]
    Keep,
    Enable,
    Disable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CatapultLimit {
    #[default]
    None,
    /// By the number of military buildings.
    Proportional,
    AtMost(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DemolitionBan {
    #[default]
    Off,
    UnderAttack,
    NearBorder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DefenderSetting {
    #[default]
    Free,
    Fixed,
    /// Also limits how many soldiers move in again during an attack.
    LimitsReoccupation,
}

/// How much stronger a higher rank is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RankStrength {
    Maximum,
    #[default]
    Medium,
    Minimum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MilitaryControl {
    #[default]
    None,
    /// The strongest soldiers can be sent home.
    Minimal,
    /// The number of soldiers per rank can be set in every building.
    Full,
}

/// How fast everything goes, and the rules that belong to it: work, growth, fights, new
/// people, the shown productivity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Pace {
    /// As in Return to the Roots. (The first one: matches saved before there was a choice
    /// go on like this.)
    Roots,
    /// As in the original game.
    #[default]
    Original,
}

/// The same for the towns of the [first game](crate::first): growth, how people find their work, what miners and
/// pigs eat, knights, carriers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FirstPace {
    /// As in the first versions of this engine, where trees and corn grow about six times as fast. (The first one:
    /// matches saved before there was a choice go on like this.)
    Quick,
    /// As in the original game.
    #[default]
    Original,
}

/// All optional rules. The comment names the add-on of Return to the Roots.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Options {
    /// (not in Return to the Roots, which has only its own.) Players of the first game have
    /// the pace of the first game.
    pub pace: Pace,
    /// (not in Return to the Roots, which has no first game.)
    pub first_pace: FirstPace,
    // Economy
    /// `REFUND_MATERIALS`: share of the materials that comes back when a building is
    /// destroyed, in quarters (0 to 4).
    pub refund_quarters: u8,
    /// `REFUND_ON_EMERGENCY`: at least half comes back while the emergency programme runs.
    pub refund_in_emergency: bool,
    /// `EXHAUSTIBLE_WATER`
    pub water: Water,
    /// `INEXHAUSTIBLE_FISH`
    pub endless_fish: bool,
    /// `GRANITEMINE_RESOURCE_BEHAVIOR` and the other three: granite, coal, iron, gold.
    pub mines: [MineBehavior; 4],
    /// `MINE_NO_OUTPUT_FALLBACK`
    pub mine_fallback: MineFallback,
    /// `CHANGE_GOLD_DEPOSITS`
    pub gold_deposits: GoldDeposits,
    /// `MANUAL_ROAD_ENLARGEMENT`: donkey roads can be ordered.
    pub manual_donkey_roads: bool,
    /// `METALWORKSBEHAVIORONZERO`: the metalworks rests when all tools are at zero.
    /// The original then makes a random tool.
    pub idle_metalworks: bool,
    /// `TOOL_ORDERING`: single tools can be ordered.
    pub tool_ordering: bool,
    /// `CUSTOM_BUILD_SEQUENCE`: the order of building sites can be set by type.
    pub custom_build_order: bool,
    /// `CHARBURNER`
    pub charburner: bool,
    /// `WINE`
    pub wine: bool,
    /// `LEATHER`
    pub leather: bool,
    /// `TRADE`: caravans to allied warehouses.
    pub trade: bool,
    /// `HALF_COST_MIL_EQUIP`: one iron and one coal give a sword and a shield.
    pub half_cost_weapons: bool,
    /// `AUTOFLAGS`: new roads get flags wherever possible (human players).
    pub auto_flags: bool,
    /// `DEMOLISH_BLD_WO_RES`: exhausted mines, quarries and so on are pulled down.
    pub demolish_exhausted: bool,
    /// `MORE_ANIMALS`: one tree in this many brings forth animals (20 in the original).
    pub trees_per_animal: u8,
    /// `DURABLE_GEOLOGIST_SIGNS`: factor for the life of the geologist's signs.
    pub sign_durability: u8,
    /// `BURN_DURATION`: how long fires burn, in percent.
    pub burn_percent: u16,
    /// `FORESTER_FARM_FIELD_AVOIDANCE`
    pub foresters_avoid_farms: bool,
    /// `FORESTER_HARBOR_AVOIDANCE`
    pub foresters_avoid_harbors: bool,
    /// (a proposal, s25client#2036): no trees next to granite, so that masons get at it.
    pub foresters_avoid_granite: bool,
    /// `FORESTER_REACH_RADIUS`
    pub forester_radius: u8,
    /// `WOODCUTTER_REACH_RADIUS`
    pub woodcutter_radius: u8,
    /// `STONEMASON_REACH_RADIUS`
    pub stonemason_radius: u8,
    // Sea
    /// `ADDITIONAL_HARBOR_SPOTS` (a proposal, s25client#1921): up to four more places for
    /// harbours.
    pub more_harbors: bool,
    /// `MAX_WATERWAY_LENGTH`: longest boat road in steps, 0 for no limit.
    pub waterway_length: u8,
    /// `SHIP_SPEED`: 0 (very slow) to 4 (very fast).
    pub ship_speed: u8,
    /// `NUM_SCOUTS_EXPLORATION`: scouts an exploration by ship needs.
    pub exploration_scouts: u8,
    /// `SEA_ATTACK`
    pub sea_attack: SeaAttack,
    // Military
    /// `LIMIT_CATAPULTS`
    pub catapults: CatapultLimit,
    /// `CATAPULTS_ATTACK_ALLIES` (a proposal, s25client#1680), as in the original.
    pub catapults_hit_allies: bool,
    /// `MAX_RANK`: highest rank, 0 to 4.
    pub max_rank: u8,
    /// `ADJUST_MILITARY_STRENGTH`
    pub rank_strength: RankStrength,
    /// `DEFENDER_BEHAVIOR`: can players set how many defenders they send?
    pub defenders: DefenderSetting,
    /// `DEMOLITION_PROHIBITION`
    pub demolition_ban: DemolitionBan,
    /// `COINS_CAPTURED_BLD`
    pub coins_on_capture: OnCapture,
    /// `ARMOR_CAPTURED_BLD`
    pub armor_on_capture: OnCapture,
    /// `NO_COINS_DEFAULT`: new military buildings do not take coins.
    pub no_coins_at_first: bool,
    /// `NO_ARMOR_DEFAULT`
    pub no_armor_at_first: bool,
    /// `NO_ALLIED_PUSH`: a new building of an ally does not take land away.
    pub no_allied_push: bool,
    /// Land goes to whoever has most influence on it, as in the first game, and not to the
    /// nearest building.
    pub influence: bool,
    /// `BATTLEFIELD_PROMOTION`: the winner of a fight rises in rank.
    pub battlefield_promotion: bool,
    /// `MILITARY_CONTROL`: what the client offers; the rules always accept the commands.
    pub military_control: MilitaryControl,
    /// `FRONTIER_DISTANCE_REACHABLE`: a border nobody can cross does not count as one.
    pub border_must_be_reachable: bool,
    /// `PEACEFULMODE`
    pub peaceful: bool,
    /// Nobody can attack before this minute, and no new building takes land away from anybody.
    /// [`u16::MAX`]: never, but the land is not safe ([`Self::peaceful`] with silent catapults).
    pub peace: u16,
    /// `SINGLE_SOLDIER_COIN_TRAINING`: a coin promotes only the weakest soldier of a building,
    /// even if he is alone, and not one of every rank.
    pub train_single_soldier: bool,
    /// `STRANDED_SOLDIER_RETURN_SEARCH`: how far stranded soldiers look for a way home, in
    /// halves of the usual distance (1, 2, 4 or 8).
    pub stranded_search_halves: u8,
    /// `STATISTICS_VISIBILITY`: only what the client shows.
    pub statistics: Comparison,
    /// How many settlers there is room for in a world of the first game: 0 as many as there,
    /// 1 twice, 2 four times as many, 3 no limit. (The second game has none that anybody meets.)
    pub settler_limit: u8,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            pace: Pace::Original,
            first_pace: FirstPace::Original,
            refund_quarters: 0,
            refund_in_emergency: false,
            water: Water::Inexhaustible,
            endless_fish: false,
            mines: [MineBehavior::Default; 4],
            mine_fallback: MineFallback::Nothing,
            gold_deposits: GoldDeposits::Keep,
            manual_donkey_roads: false,
            idle_metalworks: false,
            tool_ordering: false,
            custom_build_order: false,
            charburner: false,
            wine: false,
            leather: false,
            trade: false,
            half_cost_weapons: false,
            auto_flags: false,
            demolish_exhausted: false,
            trees_per_animal: 20,
            sign_durability: 1,
            burn_percent: 100,
            foresters_avoid_farms: false,
            foresters_avoid_harbors: false,
            foresters_avoid_granite: false,
            forester_radius: 6,
            woodcutter_radius: 6,
            stonemason_radius: 8,
            more_harbors: false,
            waterway_length: 5,
            ship_speed: 2,
            exploration_scouts: 3,
            sea_attack: SeaAttack::Off,
            catapults: CatapultLimit::None,
            catapults_hit_allies: false,
            max_rank: RANKS as u8 - 1,
            rank_strength: RankStrength::Medium,
            defenders: DefenderSetting::Free,
            demolition_ban: DemolitionBan::Off,
            coins_on_capture: OnCapture::Keep,
            armor_on_capture: OnCapture::Keep,
            no_coins_at_first: false,
            no_armor_at_first: false,
            no_allied_push: false,
            influence: false,
            battlefield_promotion: false,
            military_control: MilitaryControl::None,
            border_must_be_reachable: false,
            peaceful: false,
            peace: 0,
            train_single_soldier: false,
            stranded_search_halves: 2,
            statistics: Comparison::Everybody,
            settler_limit: 0,
        }
    }
}

impl Options {
    /// Does this building exist in the match?
    pub fn has_building(&self, building: BuildingType) -> bool {
        use BuildingType as B;
        match building {
            B::Unused => false,
            B::Charburner => self.charburner,
            B::Vineyard | B::Winery | B::Temple => self.wine,
            B::Skinner | B::Tannery | B::LeatherWorks => self.leather,
            _ => true,
        }
    }

    pub fn has_good(&self, good: Good) -> bool {
        match good {
            Good::Grapes | Good::Wine => self.wine,
            Good::Skins | Good::Leather | Good::Armor => self.leather,
            _ => true,
        }
    }

    pub fn has_job(&self, job: Job) -> bool {
        match job {
            Job::CharBurner => self.charburner,
            Job::Winegrower | Job::Vintner | Job::TempleServant => self.wine,
            Job::Skinner | Job::Tanner | Job::LeatherWorker => self.leather,
            _ => true,
        }
    }

    /// Values from a settings file or the network, brought into their range.
    pub fn checked(mut self) -> Self {
        self.refund_quarters = self.refund_quarters.min(4);
        self.trees_per_animal = self.trees_per_animal.max(1);
        self.sign_durability = self.sign_durability.clamp(1, 20);
        self.burn_percent = self.burn_percent.clamp(5, 400);
        self.max_rank = self.max_rank.min(RANKS as u8 - 1);
        self.ship_speed = self.ship_speed.min(4);
        self.stranded_search_halves = self.stranded_search_halves.clamp(1, 8);
        self.exploration_scouts = self.exploration_scouts.max(1);
        for radius in [&mut self.forester_radius, &mut self.woodcutter_radius, &mut self.stonemason_radius] {
            *radius = (*radius).clamp(1, 24);
        }
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Control {
    Human,
    Computer,
    /// Nobody plays here, the start position stays empty.
    Nobody,
    /// Plays another game on the same map, see [`guests`](crate::guests).
    Guest,
}

/// One player as set up before the match.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerSetup {
    pub control: Control,
    pub nation: Nation,
    /// Players of one team are allies from the start.
    pub team: Option<u8>,
    /// Runs his town like in the first game, see [`first`](crate::first).
    pub first: Option<Level>,
}

impl PlayerSetup {
    pub fn new(control: Control, nation: Nation, team: Option<u8>) -> Self {
        Self { control, nation, team, first: None }
    }

    pub fn human(nation: Nation) -> Self {
        Self::new(Control::Human, nation, None)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub start_wares: StartWares,
    pub exploration: Exploration,
    pub objective: Objective,
    /// Teams cannot change and win together.
    pub locked_teams: bool,
    /// Allies see what their friends see.
    pub shared_view: bool,
    pub random_start: bool,
    pub seed: u64,
    pub options: Options,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_wares: StartWares::Normal,
            exploration: Exploration::FogOfWar,
            objective: Objective::None,
            locked_teams: false,
            shared_view: true,
            random_start: false,
            seed: 123_456_789,
            options: Options::default(),
        }
    }
}
