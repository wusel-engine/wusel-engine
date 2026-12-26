// SPDX-License-Identifier: GPL-3.0-or-later
// Names, arguments and answers: the script library of the Settlers United plugin, MIT,
// Copyright (c) 2021 Settlers United.

//! The words map scripts of the Settlers United plugin have beside those of the game: `SU.…`,
//! `SUVars` and a few older names without `SU`. A script gets them if it speaks of them at all;
//! for all others nothing changes, neither their tables nor what is saved.
//!
//! What only one machine knows (the mouse, what is selected, what is seen on the screen) would
//! part the players of a network match, so it is always answered as if there were nothing.

mod buildings;
mod games;
mod land;
mod math;
mod names;
mod things;

use super::*;

/// Numbers of the functions in saved states begin here.
pub(super) const FIRST: u32 = 10_000;

/// The state of the library whose words these are.
const VERSION: &str = "0.7.0";

/// Words a script has only from here.
const WORDS: &[&str] = &[
    "SU",
    "SUVars",
    "Languages",
    "AddBuildingSU",
    "AddBuildingExSU",
    "AddConstructionSite",
    "AddConstructionSiteEx",
    "AddBeds",
    "SetBeds",
    "GetLanguage",
    "GetMapName",
    "GetMapNameRelativePath",
    "Ping",
    "PingPlayer",
    "PingTeam",
    "PingTeamOfPlayer",
    "ShowTextMessage",
    "stm",
    "AddSettlersWithBeds",
];

/// Whether a script speaks of the library anywhere, `SU` as a word of its own.
pub(crate) fn is_wanted(script: &[u8]) -> bool {
    let is_part = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
    script.split(|b| !is_part(b)).any(|w| WORDS.iter().any(|k| k.as_bytes() == w) && w != b"stm")
        // (`dbg.stm` is the game's own)
        || script.windows(8).any(|w| w == b"Game.stm")
}

/// (table in `SU`, name, function); "" = `SU` itself. Append only (saved numbers).
static ALL: &[(&str, &str, ApiFn)] = &[
    ("", "VersionOK", version_ok),
    // Buildings
    ("Buildings", "AddBuilding", buildings::add),
    ("Buildings", "AddBuildingEx", buildings::add_ex),
    ("Buildings", "AddConstructionSite", buildings::add_site),
    ("Buildings", "AddConstructionSiteEx", buildings::add_site_ex),
    ("Buildings", "CrushBuildingsInArea", buildings::crush_in_area),
    ("Buildings", "DeleteBuildingsInArea", buildings::delete_in_area),
    ("Buildings", "GetBuildings", buildings::all),
    ("Buildings", "GetBuildingsInArea", buildings::in_area),
    ("Buildings", "GetConstructionState", buildings::state),
    ("Buildings", "GetFirstBuilding", buildings::first),
    ("Buildings", "GetLastBuilding", buildings::last),
    ("Buildings", "GetNextBuilding", buildings::next),
    ("Buildings", "GetPreviousBuilding", buildings::previous),
    ("Buildings", "GetFirstBuildingInArea", buildings::first_in_area),
    ("Buildings", "GetHaltedState", buildings::halted),
    ("Buildings", "SetHaltedState", buildings::set_halted),
    ("Buildings", "ToggleHalt", buildings::toggle_halt),
    ("Buildings", "GetPriorityState", buildings::priority),
    ("Buildings", "SetPriorityState", buildings::set_priority),
    ("Buildings", "TogglePriority", buildings::toggle_priority),
    ("Buildings", "GetWorkarea", buildings::work_area),
    ("Buildings", "SetWorkarea", buildings::set_work_area),
    ("Buildings", "SetProduction", buildings::set_production),
    ("Buildings", "SetProductionPercentMode", buildings::set_percent_mode),
    ("Buildings", "SetProductionPercentage", buildings::set_percentage),
    ("Buildings", "GarrisonWarriors", buildings::fill),
    ("Buildings", "UnGarrisonWarriors", buildings::empty),
    ("Buildings", "GarrisonAllBuildings", buildings::fill_all),
    ("Buildings", "UnGarrisonAllBuildings", buildings::empty_all),
    ("Buildings", "RecruitWarriors", buildings::recruit),
    ("Buildings", "RecruitVehicle", buildings::recruit_vehicle),
    ("Buildings", "SetTradingRoute", buildings::set_route),
    ("Buildings", "TradeGood", buildings::trade),
    ("Buildings", "StoreGood", buildings::store),
    ("Buildings", "GetSelection", zero),
    ("Buildings", "StartPlacement", zero),
    ("Buildings", "IsBuildingPlacementActive", zero),
    ("Buildings", "GetActiveBuildingPlacement", zero),
    // Entity
    ("Entity", "Delete", things::delete),
    ("Entity", "DeleteEntitiesInArea", things::delete_in_area),
    ("Entity", "GetEntitiesInArea", things::in_area),
    ("Entity", "GetBaseType", things::base_type),
    ("Entity", "GetClass", things::class),
    ("Entity", "GetEntityType", things::entity_type),
    ("Entity", "GetType", things::type_of),
    ("Entity", "GetRoleClass", things::role),
    ("Entity", "GetUniqueID", things::unique),
    ("Entity", "GetOwner", things::owner),
    ("Entity", "GetPosition", things::position),
    ("Entity", "GetTribe", things::tribe),
    ("Entity", "GetHealth", things::health),
    ("Entity", "GetMaxHealth", things::max_health),
    ("Entity", "SetHealth", things::set_health),
    ("Entity", "SetHealthRelative", things::set_health_relative),
    ("Entity", "PileGetAmount", things::pile_amount),
    ("Entity", "GetNextEntityID", things::next),
    ("Entity", "GetPreviousEntityID", things::previous),
    ("Entity", "GetSelection", nothing_selected),
    ("Entity", "IsSelected", things::is_selected),
    // Settlers, Vehicles, Goods
    ("Settlers", "AddSettlersIfNeeded", things::add_if_needed),
    ("Settlers", "AddSettlersWithBeds", things::add_with_beds),
    ("Settlers", "DeleteSettlersInArea", things::delete_settlers),
    ("Settlers", "GetSettlersInArea", things::settlers),
    ("Settlers", "SetHealthInArea", things::set_health_in_area),
    ("Settlers", "SetHealthInAreaRelative", things::set_health_in_area_relative),
    ("Settlers", "GetSelection", nothing_selected),
    ("Vehicles", "DeleteVehiclesInArea", things::delete_vehicles),
    ("Vehicles", "GetVehiclesInArea", things::vehicles),
    ("Vehicles", "GetSelection", nothing_selected),
    ("Goods", "AddPileEx", things::add_goods),
    ("Goods", "DeleteGoodsInArea", things::delete_goods),
    ("Goods", "GetGoodsInArea", things::goods),
    // Game
    ("Game", "AddBeds", games::add_beds),
    ("Game", "SetBeds", games::set_beds),
    ("Game", "GetBeds", games::beds),
    ("Game", "GetLanguage", zero),
    ("Game", "GetMapName", games::map_name),
    ("Game", "GetMapNameRelativePath", games::map_name),
    ("Game", "GetNumberOfTeams", games::teams),
    ("Game", "GetPlayersOfTeam", games::players_of_team),
    ("Game", "GetTeamOfPlayer", games::team),
    ("Game", "GetStartingPosition", games::start),
    ("Game", "KillPlayerEntities", games::kill_player),
    ("Game", "Ping", games::ping),
    ("Game", "PingPlayer", games::ping_player),
    ("Game", "PingTeam", games::ping_team),
    ("Game", "PingTeamOfPlayer", games::ping_team_of_player),
    ("Game", "ShowTextMessage", games::message),
    ("Game", "stm", games::message),
    ("Game", "ClearSelection", zero),
    ("Game", "GetSelection", nothing_selected),
    ("Game", "GetMaxSelection", games::max_selection),
    ("Game", "SetMaxSelection", nop),
    ("Game", "IsCurrentlyOnScreen", zero),
    // Time, Effects, dbg
    ("Time", "GetClockHours", games::clock_hours),
    ("Time", "GetClockMinutes", games::clock_minutes),
    ("Time", "GetClockSeconds", games::clock_seconds),
    ("Time", "GetTotalHours", games::hours),
    ("Time", "GetTotalMinutes", games::minutes),
    ("Time", "GetTotalSeconds", games::seconds),
    ("Time", "GetTotalTicks", games::ticks),
    ("Effects", "AddEffect", games::effect),
    ("dbg", "Trace", games::trace),
    ("dbg", "FlushDetailedLog", nop),
    ("dbg", "Desync", nop),
    // Map
    ("Map", "DeleteAllDecoObjects", land::delete_all_objects),
    ("Map", "DeleteAllDecoStones", land::delete_all_stones),
    ("Map", "DeleteAllTrees", land::delete_all_trees),
    ("Map", "DeleteDecoStonesInArea", land::delete_stones),
    ("Map", "DeleteTreesInArea", land::delete_trees),
    ("Map", "GetDistanceLineOfSight", land::distance),
    ("Map", "GetDistancePath", land::way),
    ("Map", "GetEcoSector", land::sector),
    ("Map", "GetFogOfWar", land::fog),
    ("Map", "GetHeight", land::height),
    ("Map", "GetMousePosition", land::mouse),
    ("Map", "GetObject", land::object),
    ("Map", "GetOffsets", land::offsets),
    ("Map", "GetOwner", land::owner),
    ("Map", "GetRangeToLookupIdx", land::last_in_range),
    ("Map", "GetResource", land::resource),
    ("Map", "SetResource", land::set_resource),
    ("Map", "GetType", land::ground_type),
    ("Map", "IsDarkLand", land::is_dark),
    ("Map", "IsDarkLandBorder", land::is_dark_border),
    ("Map", "IsFoundingStone", land::is_founding_stone),
    ("Map", "IsOccupied", land::is_occupied),
    ("Map", "TakeLand", land::take),
    ("Map", "TakeMap", land::take_map),
    // Math
    ("Math", "abs", math::abs),
    ("Math", "acos", math::acos),
    ("Math", "acosh", math::acosh),
    ("Math", "asin", math::asin),
    ("Math", "asinh", math::asinh),
    ("Math", "atan", math::atan),
    ("Math", "atan2", math::atan2),
    ("Math", "atanh", math::atanh),
    ("Math", "ceil", math::ceil),
    ("Math", "clamp", math::clamp),
    ("Math", "cos", math::cos),
    ("Math", "cosh", math::cosh),
    ("Math", "deg", math::deg),
    ("Math", "exp", math::exp),
    ("Math", "floor", math::floor),
    ("Math", "fmod", math::fmod),
    ("Math", "isInf", math::is_inf),
    ("Math", "isNan", math::is_nan),
    ("Math", "log", math::log),
    ("Math", "log10", math::log10),
    ("Math", "max", math::max),
    ("Math", "min", math::min),
    ("Math", "mod", math::modulo),
    ("Math", "pow", math::pow),
    ("Math", "rad", math::rad),
    ("Math", "round", math::round),
    ("Math", "sign", math::sign),
    ("Math", "sin", math::sin),
    ("Math", "sinh", math::sinh),
    ("Math", "sqrt", math::sqrt),
    ("Math", "tan", math::tan),
    ("Math", "tanh", math::tanh),
];

/// Names that were there before the table `SU`: (table, name there, table in `SU`, name in it).
const OLDER: &[(&str, &str, &str, &str)] = &[
    ("Buildings", "AddBuildingSU", "Buildings", "AddBuilding"),
    ("Buildings", "AddBuildingExSU", "Buildings", "AddBuildingEx"),
    ("Buildings", "AddConstructionSite", "Buildings", "AddConstructionSite"),
    ("Buildings", "AddConstructionSiteEx", "Buildings", "AddConstructionSiteEx"),
    ("Game", "AddBeds", "Game", "AddBeds"),
    ("Game", "GetLanguage", "Game", "GetLanguage"),
    ("Game", "GetMapName", "Game", "GetMapName"),
    ("Game", "GetMapNameRelativePath", "Game", "GetMapNameRelativePath"),
    ("Game", "Ping", "Game", "Ping"),
    ("Game", "PingPlayer", "Game", "PingPlayer"),
    ("Game", "PingTeam", "Game", "PingTeam"),
    ("Game", "PingTeamOfPlayer", "Game", "PingTeamOfPlayer"),
    ("Game", "SetBeds", "Game", "SetBeds"),
    ("Game", "ShowTextMessage", "Game", "ShowTextMessage"),
    ("Game", "stm", "Game", "stm"),
    ("Settlers", "AddSettlersWithBeds", "Settlers", "AddSettlersWithBeds"),
    // (two functions are listed with an odd name there; both spellings are good)
    ("SU.Entity", "S4::GetTribe", "Entity", "GetTribe"),
    ("SU.Game", "S4::GetStartingPosition", "Game", "GetStartingPosition"),
];

pub(super) fn call(g: &mut Game, l: &mut Lua, id: u32, args: &[Value]) -> Result<Vec<Value>, String> {
    match ALL.get((id - FIRST) as usize) {
        Some(&(_, _, f)) => Ok(f(g, l, &A(args))),
        None => Err(format!("unknown engine function {id}")),
    }
}

/// Puts the words into a fresh Lua state.
pub(crate) fn install(l: &mut Lua) {
    let su = l.new_table();
    l.set_global("SU", su.clone());
    for (k, v) in [("VERSION", VERSION), ("MAJOR_VERSION", "0"), ("MINOR_VERSION", "7"), ("AUTHOR", "Settlers United")] {
        l.set_field(&su, k, Value::str(v));
    }
    let part = |l: &mut Lua, name: &str| match l.get_field(&su, name) {
        t @ Value::Table(_) => t,
        _ => {
            let t = l.new_table();
            l.set_field(&su, name, t.clone());
            t
        }
    };
    let number = |l: &mut Lua, t: &Value, name: &str, v: i32| l.set_field(t, name, Value::Num(v.into()));

    for &(table, all) in names::NUMBERS {
        let t = part(l, table);
        for &(name, v) in all {
            number(l, &t, name, v);
        }
    }
    let lists =
        [("Classes", names::CLASSES), ("RoleClasses", names::ROLES), ("GUIElements", names::SCREENS), ("Languages", names::LANGUAGES)];
    for (table, all) in lists {
        let t = part(l, table);
        for (v, name) in all.iter().enumerate() {
            number(l, &t, name, v as i32);
        }
    }
    let fields = [
        ("BUILDING", names::BUILDING_FIELDS),
        ("OBJECT", names::OBJECT_FIELDS),
        ("SETTLER", names::SETTLER_FIELDS),
        ("VEHICLE", names::VEHICLE_FIELDS),
    ];
    let t = part(l, "GameData");
    for (kind, all) in fields {
        for (v, name) in all.iter().enumerate() {
            number(l, &t, &format!("{kind}_FIELD_{name}"), v as i32);
        }
    }
    let t = part(l, "Resources");
    for (k, ore) in names::ORES.iter().enumerate() {
        for step in 0..16 {
            number(l, &t, &format!("{ore}_{step}"), (16 * k + step) as i32);
        }
    }
    for step in 1..=13 {
        number(l, &t, &format!("STONE_{step}"), 96 + step);
    }
    number(l, &t, "WOOD", 113);
    number(l, &t, "NONE", 0);
    let t = part(l, "Objects");
    for (v, name) in defines::MAP_OBJECT_TYPES {
        number(l, &t, name.trim_start_matches("OBJECT_"), *v);
    }
    let t = part(l, "Math");
    l.set_field(&t, "PI", Value::Num(std::f64::consts::PI));

    for (i, &(table, name, _)) in ALL.iter().enumerate() {
        let t = if table.is_empty() { su.clone() } else { part(l, table) };
        l.set_field(&t, name, Value::Host(FIRST + i as u32));
    }
    for &(table, name, there, its) in OLDER {
        let from = part(l, there);
        let f = l.get_field(&from, its);
        let t = match table.strip_prefix("SU.") {
            Some(t) => part(l, t),
            None => global_table(l, table),
        };
        l.set_field(&t, name, f);
    }
    let t = part(l, "Languages");
    l.set_global("Languages", t);
    let t = l.new_table();
    l.set_global("SUVars", t);
}

// ---------------------------------------------------------------- helpers

impl A<'_> {
    /// A number, or `d` where something else or nothing stands.
    fn opt(&self, k: usize, d: i32) -> i32 {
        if self.0.get(k).and_then(Value::to_num).is_some() { self.i(k) } else { d }
    }

    /// Whether a number stands there (a text that is one counts, as everywhere in Lua).
    fn is_num(&self, k: usize) -> bool {
        self.0.get(k).and_then(Value::to_num).is_some()
    }

    fn num(&self, k: usize) -> f64 {
        self.0.get(k).and_then(Value::to_num).unwrap_or(0.0)
    }

    /// Functions that answer a list fill the table that is given first; the older form has none
    /// and gets a new one. What stands behind the table begins at the number.
    fn list(&self) -> (Option<Value>, usize) {
        match self.0.first() {
            Some(t @ Value::Table(_)) => (Some(t.clone()), 1),
            _ => (None, 0),
        }
    }

    /// The live entity that is meant.
    fn id(&self, g: &Game, k: usize) -> Option<Id> {
        let id = Id::try_from(self.i(k)).ok().filter(|id| *id != 0)?;
        g.entities.get(id).filter(|e| e.alive).map(|e| e.id)
    }
}

/// The list in the table that was given and how many it are; or a new table and that number.
fn listed(l: &mut Lua, into: Option<Value>, all: impl IntoIterator<Item = u32>) -> Vec<Value> {
    let is_given = into.is_some();
    let t = into.unwrap_or_else(|| l.new_table());
    let mut count = 0;
    for v in all {
        count += 1;
        l.set(&t, Value::Num(count.into()), Value::Num(v.into()));
    }
    // (a list that was longer before ends here now)
    l.set(&t, Value::Num((count + 1).into()), Value::Nil);
    if is_given { n(count) } else { vec![t, Value::Num(count.into())] }
}

fn nothing_selected(_: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    listed(l, a.list().0, [])
}

fn both(x: i32, y: i32) -> Vec<Value> {
    vec![Value::Num(x.into()), Value::Num(y.into())]
}

fn is_player(g: &Game, p: i32) -> bool {
    (1..=g.players.len() as i32).contains(&p)
}

/// `SU.VersionOK("0.4.2")`: whether the library is at least that new.
fn version_ok(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let parts = |t: &str| t.split('.').map(|p| p.trim().parse::<i32>().ok()).collect::<Option<Vec<i32>>>();
    let text = match a.v(0) {
        Value::Str(s) => s.to_string_lossy(),
        Value::Num(x) => x.to_string(),
        _ => return n(0),
    };
    let (Some(mut asked), Some(mut here)) = (parts(&text), parts(VERSION)) else { return n(0) };
    let most = asked.len().max(here.len());
    asked.resize(most, 0);
    here.resize(most, 0);
    b(here >= asked)
}
