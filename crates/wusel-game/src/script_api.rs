//! The engine API exported to map scripts: constant tables, function tables
//! and the engine globals.
//!
//! Conventions: arguments by position, missing → 0, numbers truncated toward
//! zero, invalid input → do nothing / return 0, results are numbers
//! (predicates 0/1). Functions whose subsystem does not exist yet (vehicles,
//! magic, AI, fog, tutorial GUI) are stubs with neutral results.
//!
//! API entries are referenced by index from saved states (`Value::Host`):
//! append new entries at the end only.

pub(crate) mod su;

use crate::entity::{Activity, Id, Kind, PileRole};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::ids::building;
use crate::script::{ScriptOutput, event};
use crate::world::{flag, ground};
use wusel_formats::defines;
use wusel_script::{Lua, Value};

/// Arguments with the engine's conversion rules.
pub struct A<'a>(&'a [Value]);

impl A<'_> {
    /// Integer argument (missing, nil, non-numeric → 0; truncated).
    pub fn i(&self, k: usize) -> i32 {
        match self.0.get(k).and_then(Value::to_num) {
            Some(n) if n.is_finite() => n.trunc().clamp(i32::MIN as f64, i32::MAX as f64) as i32,
            _ => 0,
        }
    }

    /// Integer argument with a default when absent or nil.
    pub fn i_or(&self, k: usize, d: i32) -> i32 {
        if self.0.get(k).is_none_or(Value::is_nil) {
            d
        } else {
            self.i(k)
        }
    }

    pub fn s(&self, k: usize) -> Option<String> {
        match self.0.get(k) {
            Some(Value::Str(s)) => Some(s.to_string_lossy()),
            _ => None,
        }
    }

    pub fn v(&self, k: usize) -> Value {
        self.0.get(k).cloned().unwrap_or_default()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

type ApiFn = fn(&mut Game, &mut Lua, &A) -> Vec<Value>;

fn n(x: i32) -> Vec<Value> {
    vec![Value::Num(x as f64)]
}

fn b(x: bool) -> Vec<Value> {
    n(x as i32)
}

fn none() -> Vec<Value> {
    Vec::new()
}

fn zero(_: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    n(0)
}

fn nop(_: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    none()
}

pub fn call(g: &mut Game, l: &mut Lua, id: u32, args: &[Value]) -> Result<Vec<Value>, String> {
    if id >= su::FIRST {
        return su::call(g, l, id, args);
    }
    match API.get(id as usize) {
        Some(&(_, _, f)) => Ok(f(g, l, &A(args))),
        None => Err(format!("unknown engine function {id}")),
    }
}

// ---------------------------------------------------------------- tables

/// (table, cut prefix length, define tables).
const DEFINE_TABLES: &[(&str, usize, &[&[(i32, &str)]])] = &[
    (
        "Buildings",
        9,
        &[
            defines::BUILDING_TYPES,
            defines::BUILDING_GFX_JOBS_INCL_PATCHES,
        ],
    ),
    ("Effects", 7, &[defines::EFFECTS]),
    ("Goods", 5, &[defines::GOODS]),
    (
        "Settlers",
        8,
        &[
            defines::SETTLER_TYPES,
            defines::SETTLER_JOB_PARTS_ANIMATIONS,
        ],
    ),
    ("Sounds", 6, &[defines::SOUND_EFFECTS]),
    (
        "Vehicles",
        8,
        &[defines::VEHICLE_TYPES, defines::VEHICLE_GFX_JOBS],
    ),
];

const FIXED: &[(&str, &[(&str, i32)])] = &[
    (
        "Buildings",
        &[("UNDERCONSTRUCTION", 0), ("READY", 1), ("ALL", 2)],
    ),
    (
        "Game",
        &[
            ("RACE_ROMAN", 0),
            ("RACE_VIKING", 1),
            ("RACE_MAYA", 2),
            ("RACE_DARK", 3),
            ("RACE_TROJAN", 4),
        ],
    ),
    (
        "Goods",
        &[
            ("PILE_PRODUCTION", 0),
            ("PILE_DELIVER", 1),
            ("PILE_STORAGE", 2),
            ("PILE_ANYWHERE", 3),
        ],
    ),
    (
        "Magic",
        &[
            ("SPELL_DIVINE_PRESENT", 0),
            ("SPELL_CONVERT_GOOD", 1),
            ("SPELL_FOOD", 2),
            ("SPELL_TERRAIN", 3),
            ("SPELL_DEFENSE", 4),
            ("SPELL_ATTACK", 5),
            ("SPELL_SOLDIER", 6),
            ("SPELL_SPECIAL", 7),
        ],
    ),
    (
        "Events",
        &[
            ("FIRST_TICK_OF_NEW_GAME", 1),
            ("FIRST_TICK_OF_NEW_OR_LOADED_GAME", 2),
            ("VICTORY_CONDITION_CHECK", 3),
            ("TICK", 4),
            ("FIVE_TICKS", 5),
            ("SPACE", 7),
            ("DRAG_BUILDING", 8),
            ("WARRIOR_SENT", 9),
            ("CRUSH_BUILDING", 10),
            ("BUILD_PRIO", 11),
            ("WORK_STATUS", 12),
            ("WORK_AREA", 13),
            ("SHOW_WORK_AREA", 14),
            ("ZOOM_FACTOR_CHANGED", 15),
            ("COMMAND", 16),
            ("GOODARRIVE", 17),
            ("SETTLER_CHANGE_TYPE", 18),
            ("MENUCLICK", 19),
            ("CREATE_FOUNDATION_CART", 20),
            ("PRODUCTION", 21),
            ("MAGIC_SPELL_CAST", 22),
        ],
    ),
    ("Settlers", &[("ANY_SETTLER", 1094)]),
    (
        "Vehicles",
        &[
            ("ALL", 0),
            ("BIRTH", 1),
            ("READY", 2),
            ("FOUNDATION_CART", 1030),
        ],
    ),
    (
        "Menu",
        &[
            ("BUILDING_BASIC", 3424),
            ("BUILDING_FOOD", 3425),
            ("BUILDING_METAL", 3426),
            ("BUILDING_TOWN", 3427),
            ("BUILDING_MILITARY", 3428),
            ("SETTLERSTATISTIC", 3432),
            ("FREECARRIER", 3440),
            ("SETTLERPRODUCTION", 3448),
            ("AVAILABLE_GOODS", 3456),
            ("TRANSPORTPRIORITY", 3464),
            ("GOODDISTRIBUTION", 3472),
            ("MAGIC_SIDEBAR", 3592),
            ("GROUP_SIDEBAR", 3600),
            ("ADDSOLDIER_SIDEBAR", 3608),
            ("TOOL_SIDEBAR", 3616),
            ("WEAPON_SIDEBAR", 3624),
            ("SPECIALIST_SIDEBAR", 3632),
            ("GOODSOUT_SIDEBAR", 3640),
            ("TRADE_SIDEBAR", 3648),
            ("STORAGE_SIDBAR", 3656),
            ("EYECATCHER_SIDBAR", 3664),
            ("ADDVEHICLE_SIDBAR", 3672),
        ],
    ),
    (
        "AI",
        &[
            ("DIFFICULTY_LEVEL_EASY", 1),
            ("DIFFICULTY_LEVEL_NORMAL", 2),
            ("DIFFICULTY_LEVEL_HARD", 3),
            ("ATTACK_MODE_DONT_ATTACK", 0),
            ("ATTACK_MODE_DEFENSIVE", 1),
            ("ATTACK_MODE_NORMAL", 2),
            ("ATTACK_MODE_AGGRESSIVE", 3),
            ("CMD_MOVE_HOME", 7),
            ("CMD_MOVE_AND_VANISH", 8),
            ("CMD_SUICIDE_MISSION", 9),
            ("CMD_MOVE_AND_STAY", 13),
        ],
    ),
];

/// `Dialog` ids 0..74 in order (each prefixed `DLG_`).
const DIALOGS: &[&str] = &[
    "MINIMAP",
    "MAINBAREXT1",
    "MAINBAREXT2",
    "BUILDSUBMENU",
    "FIGURESSUBMENU",
    "PRODUCTIONSUBMENU",
    "STATISTICSUBMENU",
    "OPTIONSUBMENU",
    "LOADSAVESUBMENU",
    "BUILDBASIC",
    "BUILDMETAL",
    "BUILDFOOD",
    "BUILDTOWN",
    "BUILDMILITARY",
    "BUILDCONTEXT",
    "BUILDING",
    "MILITARYBUILDINGCONTEXT",
    "PORTCONTEXT",
    "RESSOURCECOLLECTORCONTEXT",
    "RESSOURCEUPGRADECONTEXT",
    "SMALLTEMPLECONTEXT",
    "TOOLSMITHCONTEXT",
    "BARRACKSCONTEXT",
    "STORAGECONTEXT",
    "SHIPVEHICLECONTEXT",
    "TRANSPORTPRIORITY",
    "GOODDISTRIBUTION",
    "AVAILABLEGOODS",
    "STATISTICWARRIOR",
    "SETTLERFINDMENU",
    "SETTLERPRODUCTIONMENU",
    "SETTLERSTATISTICMENU",
    "FREECARRIERMENU",
    "LOADSAVECONTEXT",
    "QUITGAMECONTEXT",
    "BRIEFINGCONTEXT",
    "SETTINGSGRAPHIC",
    "SETTINGSSOUND",
    "SETTINGSGAME",
    "SETTINGSMESSAGES",
    "VEHICLESCONTEXT",
    "VEHICLELOADCONTEXT",
    "FERRYLOADCONTEXT",
    "YESNO",
    "SPECIALISTSCONTEXT",
    "SOLDIERCONTEXT",
    "WEAPONSMITHBAR",
    "ADDTOOLBAR",
    "ADDSOLDIERBAR",
    "ADDSPECIALISTBAR",
    "ADDSTORAGEBAR",
    "ADDVEHICLEBAR",
    "EYECATCHERBAR",
    "GOODSOUTBAR",
    "GOODSTRADEBAR",
    "GROUP",
    "MAGICSPELLBAR",
    "CHATENTRYCONTEXT",
    "CHAT",
    "INCOMINGMESSAGE",
    "MESSAGES800H",
    "MESSAGES800F",
    "MESSAGES1024H",
    "MESSAGES1024F",
    "MESSAGES1280H",
    "MESSAGES1280F",
    "TUTORIAL800H",
    "TUTORIAL800F",
    "TUTORIAL1024H",
    "TUTORIAL1024F",
    "TUTORIAL1280H",
    "TUTORIAL1280F",
    "WINLOSS",
    "EXTENDEDTOOLTIP",
    "CLOCK",
];

/// The `Control` ids used by shipped scripts (the full list of 607 lives
/// in the executable). Unknown ones read as nil → 0, as in the game.
const CONTROLS: &[(&str, i32)] = &[
    ("DLG_MINIMAP_CMD_BUILD", 606),
    ("DLG_MINIMAP_CMD_FIGURES", 607),
    ("DLG_MINIMAP_CMD_PRODUCTION", 608),
    ("DLG_MINIMAP_CMD_STATISTICS", 609),
    ("DLG_BUILDSUBMENU_CMD_BASIC", 536),
    ("DLG_BUILDSUBMENU_CMD_METAL", 537),
    ("DLG_BUILDSUBMENU_CMD_FOOD", 538),
    ("DLG_BUILDSUBMENU_CMD_TOWN", 539),
    ("DLG_BUILDSUBMENU_CMD_MILITARY", 540),
    ("DLG_BUILDBASIC_CMD_SAWMILL", 373),
    ("DLG_BUILDBASIC_CMD_FORESTERHUT", 375),
    ("DLG_BUILDBASIC_CMD_STONEMINERHUT", 377),
    ("DLG_BUILDBASIC_CMD_LUMBERHUT", 379),
    ("DLG_BUILDBASIC_CMD_RESIDENTIALA", 381),
    ("DLG_BUILDBASIC_CMD_STONEMINE", 401),
    ("DLG_BUILDFOOD_CMD_ANIMALRANCH", 428),
    ("DLG_BUILDFOOD_CMD_SLAUGHTERHOUSE", 430),
    ("DLG_BUILDFOOD_CMD_GRAINFARM", 432),
    ("DLG_BUILDFOOD_CMD_MILL", 434),
    ("DLG_BUILDFOOD_CMD_FISHERHUT", 435),
    ("DLG_BUILDFOOD_CMD_HUNTERHUT", 436),
    ("DLG_BUILDFOOD_CMD_WATERWORKHUT", 446),
    ("DLG_BUILDFOOD_CMD_BAKERY", 451),
    ("DLG_BUILDFOOD_CMD_VINYARD", 2035),
    ("DLG_BUILDMETAL_CMD_IRONMINE", 474),
    ("DLG_BUILDMETAL_CMD_SMELTIRON", 476),
    ("DLG_BUILDMETAL_CMD_COALMINE", 478),
    ("DLG_BUILDMETAL_CMD_GOLDMINE", 480),
    ("DLG_BUILDMETAL_CMD_SMELTGOLD", 481),
    ("DLG_BUILDMETAL_CMD_TOOLSMITH", 482),
    ("DLG_BUILDMETAL_CMD_WEAPONSMITH", 492),
    ("DLG_BUILDMETAL_CMD_SULFURMINE", 498),
    ("DLG_BUILDMILITARY_CMD_GUARDTOWERSMALL", 505),
    ("DLG_BUILDMILITARY_CMD_BARRACKS", 509),
    ("DLG_BUILDMILITARY_CMD_GUARDTOWERBIG", 511),
    ("DLG_BUILDMILITARY_CMD_HEALERHUT", 513),
    ("DLG_BUILDMILITARY_CMD_LOOKOUTTOWER", 525),
    ("DLG_BUILDMILITARY_CMD_VEHICLEHALL", 526),
    ("DLG_BUILDTOWN_CMD_MARKETPLACE", 541),
    ("DLG_BUILDTOWN_CMD_SHIPYARD", 543),
    ("DLG_BUILDTOWN_CMD_STORAGEAREA", 545),
    ("DLG_BUILDTOWN_CMD_LANDSCAPEMAKERHUT", 548),
    ("DLG_BUILDTOWN_CMD_SMALLTEMPLE", 557),
    ("DLG_BUILDTOWN_CMD_BIGTEMPLE", 558),
    ("DLG_BUILDEYECATCHER_CMD_EYE00", 676),
    ("DLG_BUILDEYECATCHER_CMD_EYE01", 672),
    ("DLG_BUILDEYECATCHER_CMD_EYE02", 678),
    ("DLG_BUILDEYECATCHER_CMD_EYE03", 695),
    ("DLG_BUILDEYECATCHER_CMD_EYE04", 674),
    ("DLG_BUILDEYECATCHER_CMD_EYE05", 679),
    ("DLG_BUILDEYECATCHER_CMD_EYE06", 680),
    ("DLG_BUILDEYECATCHER_CMD_EYE07", 690),
    ("DLG_BUILDEYECATCHER_CMD_EYE08", 698),
    ("DLG_BUILDEYECATCHER_CMD_EYE09", 705),
    ("DLG_BUILDEYECATCHER_CMD_EYE10", 706),
    ("DLG_BUILDEYECATCHER_CMD_EYE11", 707),
    ("DLG_BUILDCONTEXT_CMD_WORKAREA", 405),
    ("DLG_ADDSOLDIERBAR_CMD_SWO1", 141),
    ("DLG_ADDSOLDIERBAR_CMD_SWO2", 142),
    ("DLG_ADDSOLDIERBAR_CMD_BOW0", 143),
    ("DLG_ADDSOLDIERBAR_CMD_BOW1", 144),
    ("DLG_ADDSOLDIERBAR_CMD_BOW2", 145),
    ("DLG_ADDSOLDIERBAR_CMD_SPE0", 146),
    ("DLG_ADDSOLDIERBAR_CMD_8UP", 162),
    ("DLG_ADDSOLDIERBAR_CMD_1UP", 164),
    ("DLG_ADDSTORAGEBAR_CMD_07", 196),
    ("DLG_ADDSTORAGEBAR_CMD_15", 204),
    ("DLG_ADDSTORAGEBAR_CMD_16", 205),
    ("DLG_ADDTOOLBAR_CMD_1UP", 225),
    ("DLG_ADDTOOLBAR_CMD_PICKAXE", 229),
    ("DLG_ADDTOOLBAR_CMD_SAW", 233),
    ("DLG_ADDVEHICLEBAR_CMD_1UP", 248),
    ("DLG_ADDVEHICLEBAR_CMD_VEHICLE1", 253),
    ("DLG_ADDVEHICLEBAR_CMD_VEHICLE2", 254),
    ("DLG_BARRACKSCONTEXT_CMD_SIDEBAR", 344),
    ("DLG_FIGURESSUBMENU_CMD_SETTLERPRODUCTION", 745),
    ("DLG_FIGURESSUBMENU_CMD_CARRIER", 746),
    ("DLG_FIGURESSUBMENU_CMD_FINDSETTLER", 748),
    ("DLG_FREECARRIERMENU_CMD_1UP", 758),
    ("DLG_FREECARRIERMENU_CMD_BUILDER", 760),
    ("DLG_FREECARRIERMENU_CMD_DIGGER", 761),
    ("DLG_GOODSOUTBAR_CMD_8UP", 807),
    ("DLG_GOODSOUTBAR_CMD_GROUPBASICS", 824),
    ("DLG_GOODSOUTBAR_CMD_02", 831),
    ("DLG_MAGICSPELLBAR_CMD_SPELL0", 932),
    ("DLG_MAGICSPELLBAR_CMD_SPELL1", 933),
    ("DLG_MAGICSPELLBAR_CMD_SPELL2", 934),
    ("DLG_MAGICSPELLBAR_CMD_SPELL3", 935),
    ("DLG_MAGICSPELLBAR_CMD_SPELL4", 936),
    ("DLG_MAGICSPELLBAR_CMD_SPELL5", 937),
    ("DLG_MAGICSPELLBAR_CMD_SPELL6", 938),
    ("DLG_MAGICSPELLBAR_CMD_SPELL7", 939),
    ("DLG_MILITARYBUILDINGCONTEXT_CMD_DESTROYBUILDING", 971),
    ("DLG_MILITARYBUILDINGCONTEXT_CMD_FULL", 999),
    ("DLG_MILITARYBUILDINGCONTEXT_CMD_EMPTY", 1000),
    ("DLG_PORTCONTEXT_CMD_SIDEBARGOODSOUT", 1060),
    ("DLG_PORTCONTEXT_CMD_TARGET", 1061),
    ("DLG_RESOURCECOLLECTORCONTEXT_CMD_WORKAREA", 1084),
    ("DLG_RESOURCEUPGRADECONTEXT_CMD_STOPBUILD", 1099),
    ("DLG_RESOURCEUPGRADECONTEXT_CMD_SIDEBAR", 1138),
    ("DLG_SETTLERFINDMENU_CMD_GEOLOGIST", 1241),
    ("DLG_SETTLERFINDMENU_CMD_THIEF", 1244),
    ("DLG_SETTLERFINDMENU_CMD_SINGLE", 1245),
    ("DLG_SETTLERFINDMENU_CMD_SCREEN", 1246),
    ("DLG_SETTLERFINDMENU_CMD_ECOSECTOR", 1247),
    ("DLG_SETTLERPRODUCTIONMENU_CMD_GARDENER", 1251),
    ("DLG_SETTLERPRODUCTIONMENU_CMD_GEOLOGIST", 1252),
    ("DLG_SETTLERPRODUCTIONMENU_CMD_PIONEER", 1254),
    ("DLG_SETTLERPRODUCTIONMENU_CMD_THIEF", 1255),
    ("DLG_SETTLERPRODUCTIONMENU_CMD_8UP", 1269),
    ("DLG_SETTLERPRODUCTIONMENU_CMD_8DOWN", 1270),
    ("DLG_SETTLERPRODUCTIONMENU_CMD_1UP", 1271),
    ("DLG_SHIPVEHICLECONTEXT_CMD_SIDEBAR", 1381),
    ("DLG_SOLDIERCONTEXT_CMD_MAGICSIDEBAR", 1444),
    ("DLG_STORAGECONTEXT_CMD_SIDEBAR", 1623),
    ("DLG_TOOLSMITHCONTEXT_CMD_STOPBUILD", 1636),
    ("DLG_TUTORIAL_CMD_RESET", 1711),
    ("DLG_TUTORIAL_CMD_NEXT", 1712),
    ("DLG_VEHICLELOADCONTEXT_CMD_MORPH2FOUNDATIONCART", 1750),
    ("DLG_VEHICLELOADCONTEXT_CMD_VILLAGE", 1751),
    ("DLG_VEHICLESCONTEXT_CMD_LOAD", 1764),
    ("DLG_WEAPONSMITHBAR_CMD_1UP", 1770),
    ("DLG_WEAPONSMITHBAR_CMD_SWORD", 1775),
    ("DLG_WEAPONSMITHBAR_CMD_BOW", 1776),
    ("DLG_WEAPONSMITHBAR_CMD_BATTLEAXE", 2912),
    ("DLG_YESNO_CMD_YES", 1799),
];

fn global_table(l: &mut Lua, name: &str) -> Value {
    let t = l.get_global(name);
    if matches!(t, Value::Table(_)) {
        return t;
    }
    let t = l.new_table();
    l.set_global(name, t.clone());
    t
}

/// Create all engine globals in a fresh Lua state (step 1).
pub fn install(l: &mut Lua) {
    for &(table, cut, sources) in DEFINE_TABLES {
        let t = global_table(l, table);
        for src in sources {
            for &(v, name) in src.iter() {
                if name.len() > cut {
                    l.set_field(&t, &name[cut..], Value::Num(v as f64));
                }
            }
        }
    }
    for &(table, entries) in FIXED {
        let t = global_table(l, table);
        for &(k, v) in entries {
            l.set_field(&t, k, Value::Num(v as f64));
        }
    }
    let t = global_table(l, "Dialog");
    for (i, d) in DIALOGS.iter().enumerate() {
        l.set_field(&t, &format!("DLG_{d}"), Value::Num(i as f64));
    }
    let t = global_table(l, "Control");
    for &(k, v) in CONTROLS {
        l.set_field(&t, k, Value::Num(v as f64));
    }
    global_table(l, "Vars");
    for (i, &(table, name, _)) in API.iter().enumerate() {
        if table.is_empty() {
            l.set_global(name, Value::Host(i as u32));
        } else {
            let t = global_table(l, table);
            l.set_field(&t, name, Value::Host(i as u32));
        }
    }
}

// ---------------------------------------------------------------- helpers

fn valid_xy(g: &Game, x: i32, y: i32) -> bool {
    g.world.inside(Pos::new(x, y))
}

fn valid_r(r: i32) -> bool {
    (1..=74).contains(&r)
}

/// Good of `good` as seen by a pile owner of `tribe`.
pub fn convert_good(tribe: u8, good: u8) -> u8 {
    let map: &[(&[u8], u8)] = match tribe {
        0 => &[
            (&[1, 19, 42], 16),
            (&[23, 35, 41], 37),
            (&[13, 26, 39], 30),
            (&[5, 38], 34),
            (&[6], 8),
        ],
        1 => &[
            (&[1, 42], 19),
            (&[35, 37, 41], 23),
            (&[13, 30, 39], 26),
            (&[6, 38], 5),
        ],
        2 => &[
            (&[19, 42], 1),
            (&[23, 37, 41], 35),
            (&[30, 26, 39], 13),
            (&[5, 38], 6),
        ],
        4 => &[
            (&[19, 1], 42),
            (&[37, 23, 35], 41),
            (&[30, 26, 13], 39),
            (&[5, 6], 38),
        ],
        _ => return crate::folk::own_good(tribe, good),
    };
    map.iter()
        .find(|(from, _)| from.contains(&good))
        .map_or(good, |&(_, to)| to)
}

/// Settler standing on a cell (not inside a building).
fn settler_at(g: &Game, c: Pos) -> Option<Id> {
    let id = g.world.map_obj[g.world.idx(c)];
    let e = g.entities.get(id)?;
    match &e.kind {
        Kind::Settler(s) if e.alive && s.visible => Some(id),
        _ => None,
    }
}

fn kill_settler(g: &mut Game, id: Id, visible: bool) {
    let Some(e) = g.entities.get(id) else { return };
    let pos = e.pos;
    if g.unit(id).is_some() {
        // Units on the map; ones inside buildings are not selectable.
        if g.on_map(id) {
            if visible {
                g.kill_entity(id, 0);
            } else {
                g.remove_from_map(id);
            }
        }
        return;
    }
    let Some(s) = g.entities.settler(id) else {
        return;
    };
    // Settlers busy with jobs hold reservations; only free ones are removed.
    if !matches!(s.activity, Activity::Idle | Activity::GoTo { .. }) || s.home != 0 {
        return;
    }
    let carrying = s.carrying;
    if carrying != 0 {
        g.drop_goods(pos, carrying, 1);
    }
    let i = g.world.idx(pos);
    if g.world.map_obj[i] == id {
        g.world.map_obj[i] = 0;
    }
    if let Some(e) = g.entities.get_mut(id) {
        e.alive = false;
    }
    g.sched.bury(id);
}

fn buildings_of(g: &Game, p: i32, btype: i32) -> Vec<Id> {
    g.entities
        .of(u8::try_from(p).unwrap_or(0))
        .filter(|e| {
            e.alive
                && e.owner as i32 == p
                && matches!(&e.kind, Kind::Building(b) if i32::from(building::plain(b.btype)) == btype)
        })
        .map(|e| e.id)
        .collect()
}

fn status_ok(g: &Game, id: Id, status: i32) -> bool {
    let ready = g.entities.building(id).is_some_and(|b| b.site.is_none());
    match status {
        0 => !ready,
        1 => ready,
        _ => true,
    }
}

// ---------------------------------------------------------------- globals

fn reg_func(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    let f = a.v(0);
    if !g.script.registering {
        log::debug!("script: reg_func outside register_functions ignored");
        return none();
    }
    if !f.is_function() || l.registry.iter().any(|r| r.raw_eq(&f)) || l.registry.len() >= 64 {
        return none();
    }
    l.registry.push(f);
    none()
}

fn func_index(l: &Lua, f: &Value) -> Option<u8> {
    l.registry.iter().position(|r| r.raw_eq(f)).map(|i| i as u8)
}

fn request_events_impl(g: &mut Game, l: &mut Lua, a: &A, first: usize, last: usize, on: bool) {
    let Some(fi) = func_index(l, &a.v(0)) else {
        log::debug!("script: request for an unregistered function ignored");
        return;
    };
    for k in first..last {
        let ev = a.i(k);
        if !(1..=22).contains(&ev) {
            continue;
        }
        if on {
            g.script.request(fi, ev as usize);
        } else {
            g.script.unrequest(fi, ev as usize);
        }
    }
}

fn request_event(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    request_events_impl(g, l, a, 1, 2, true);
    none()
}

fn request_events(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    request_events_impl(g, l, a, 1, a.len(), true);
    none()
}

fn unrequest_event(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    request_events_impl(g, l, a, 1, 2, false);
    none()
}

fn unrequest_events(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    request_events_impl(g, l, a, 1, a.len(), false);
    none()
}

fn error_message(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let m = a.s(0).unwrap_or_default();
    log::warn!("script _ERRORMESSAGE: {m}");
    g.script.outbox.push(ScriptOutput::Error(m));
    none()
}

// ---------------------------------------------------------------- Game

fn game_time(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    n((g.game_seconds() / 60) as i32)
}

fn game_random(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let m = a.i(0);
    if !(1..=10000).contains(&m) {
        return n(0);
    }
    n(g.rng.scaled(m as u32) as i32)
}

fn game_random100(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    n((g.rng.next() % 100) as i32)
}

fn get_difficulty(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    n(g.script.setup.difficulty as i32)
}

fn local_player(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    n(g.script.local_player() as i32)
}

fn number_of_players(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    n(g.script.players() as i32)
}

fn player_race(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let p = a.i(0);
    if !(1..=g.players.len() as i32).contains(&p) {
        return n(0);
    }
    // (scripts know the tribes of the game's files only)
    n(crate::folk::kin(g.tribe_of(p as u8)) as i32)
}

fn show_text(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    if let Some(name) = a.s(0) {
        g.script.outbox.push(ScriptOutput::Text {
            name,
            x: a.i(1),
            y: a.i(2),
        });
    }
    none()
}

fn show_clock(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    g.script.outbox.push(ScriptOutput::Clock(a.i(0)));
    none()
}

fn has_player_lost(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    b(g.has_lost(a.i(0)))
}

fn player_lost(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    g.mark_player_lost(a.i(0));
    none()
}

fn enemy_players_lost(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let p = a.i(0);
    if !g.script.used(p) {
        return none();
    }
    let team = g.alliance(p as u8);
    for q in 1..=g.script.players() as i32 {
        if g.alliance(q as u8) != team {
            g.mark_player_lost(q);
        }
    }
    none()
}

fn default_player_lost_check(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    g.default_player_lost_check(a.i(0));
    none()
}

fn default_players_lost_check(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    g.default_players_lost_check();
    none()
}

fn default_game_end_check(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    g.default_game_end_check(a.s(0), a.s(1));
    none()
}

fn disable_last_n_players(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    g.script.hidden_in_statistic = a.i(0).clamp(0, 8) as u8;
    none()
}

fn find_any_unit(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, x, y, r) = (a.i(0), a.i(1), a.i(2), a.i(3));
    if !g.script.used(p) || !valid_xy(g, x, y) || !valid_r(r) {
        return n(0);
    }
    let c = Pos::new(x, y);
    let found = g.entities.of(u8::try_from(p).unwrap_or(0)).any(|e| {
        e.alive
            && e.owner as i32 == p
            && matches!(&e.kind, Kind::Settler(s) if s.visible)
            && e.pos.dist(c) <= r
    });
    b(found)
}

fn is_area_owned(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, x, y, r) = (a.i(0), a.i(1), a.i(2), a.i(3));
    if !valid_xy(g, x, y) || !valid_r(r) {
        return n(0);
    }
    let ok = g.spiral_area(x, y, r).into_iter().all(|c| {
        let i = g.world.idx(c);
        g.world.ground[i] <= 8 || g.world.owner[i] as i32 == p
    });
    b(ok)
}

fn is_area_dark(g: &mut Game, a: &A, want_dark: bool) -> Vec<Value> {
    let (x, y, r) = (a.i(0), a.i(1), a.i(2));
    if !valid_xy(g, x, y) || !valid_r(r) {
        return n(0);
    }
    let cells = g.spiral_area(x, y, r);
    let ok = if want_dark {
        cells.iter().all(|&c| g.world.flag(c, flag::DARK))
    } else {
        !cells.iter().any(|&c| g.world.flag(c, flag::DARK))
    };
    b(ok)
}

fn is_area_dark_land(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    is_area_dark(g, a, true)
}

fn is_area_green(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    is_area_dark(g, a, false)
}

fn trees_in_area(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (x, y, r) = (a.i(0), a.i(1), a.i(2));
    if !valid_xy(g, x, y) || !valid_r(r) {
        return n(0);
    }
    let c = g
        .spiral_area(x, y, r)
        .iter()
        .filter(|&&c| (1..=22).contains(&g.world.deco[g.world.idx(c)]))
        .count();
    n(c as i32)
}

/// AI squares are 16×16 cells; count those with ≥ k dark cells.
fn squares_with_dark_land(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let k = a.i(0);
    if k > 255 {
        return n(0);
    }
    let (w, h) = (g.world.w, g.world.h);
    let (across, down) = g.world.squares(16);
    let mut count = 0;
    for sy in 0..down {
        for sx in 0..across {
            let mut dark = 0;
            for y in sy * 16..(sy * 16 + 16).min(h) {
                for x in sx * 16..(sx * 16 + 16).min(w) {
                    if g.world.flags[(y * w + x) as usize] & flag::DARK != 0 {
                        dark += 1;
                    }
                }
            }
            if dark >= k {
                count += 1;
            }
        }
    }
    n(count)
}

fn areas_connected(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p1, x1, y1, p2, x2, y2) = (a.i(0), a.i(1), a.i(2), a.i(3), a.i(4), a.i(5));
    let s = &g.script;
    if !s.used(p1) || !s.used(p2) || g.alliance(p1 as u8) != g.alliance(p2 as u8) {
        return n(0);
    }
    if !valid_xy(g, x1, y1) || !valid_xy(g, x2, y2) {
        return n(0);
    }
    let first = |g: &Game, p: i32, x: i32, y: i32| {
        g.spiral_area(x, y, 15).into_iter().find(|&c| {
            let i = g.world.idx(c);
            g.world.flags[i] & flag::BLOCKED == 0 && g.world.owner[i] as i32 == p
        })
    };
    let (Some(a1), Some(a2)) = (first(g, p1, x1, y1), first(g, p2, x2, y2)) else {
        return n(0);
    };
    // p1's land units walk on own and allied land: search the tiling's land
    // tiles owned by p1's alliance from a1's tile to a2's.
    let t = g.tiling();
    let (Some(from), Some(to)) = (t.tile_of_pos(&g.world, a1), t.tile_of_pos(&g.world, a2)) else {
        return n(0);
    };
    let ally = g.alliance(p1 as u8);
    let ok = |id: u32| {
        let tl = &t.tiles[id as usize];
        let o = tl.owner();
        tl.alive && tl.ty & crate::tiling::CLASS_LAND != 0 && o > 0 && g.alliance(o) == ally
    };
    let mut seen = vec![false; t.tiles.len()];
    let mut stack = vec![from];
    seen[from as usize] = true;
    while let Some(id) = stack.pop() {
        if id == to {
            return n(1);
        }
        for &l in &t.tiles[id as usize].links {
            if (l as usize) < seen.len() && !seen[l as usize] && ok(l) {
                seen[l as usize] = true;
                stack.push(l);
            }
        }
    }
    n(0)
}

fn set_fighting_strength(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, pct) = (a.i(0), a.i(1));
    if !g.script.used(p) || pct == 0 {
        return none();
    }
    // The military module clamps the override to [base, 384].
    if let Some(mp) = g.mil_player(p as u8) {
        mp.strength_override = pct.max(0);
    }
    g.recompute_strength();
    none()
}

fn offence_strength(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let p = a.i(0);
    if !g.script.used(p) {
        return n(0);
    }
    n((g.offence(p as u8) * 100) >> 8)
}

fn reset_fogging(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    g.script.outbox.push(ScriptOutput::ResetFog);
    none()
}

fn allies_dont_reveal(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    g.script.allies_dont_reveal_fog = a.i(0) != 0;
    none()
}

fn land_explored_check(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    g.script.land_explored_check = a.i(0) != 0;
    none()
}

fn land_explored(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    let done = g.explore.as_ref().is_some_and(|f| f.almost_all_explored(g));
    n(done as i32)
}

// ---------------------------------------------------------------- Buildings

fn add_building(g: &mut Game, a: &A, ring: usize) -> Vec<Value> {
    let (x, y, p, t) = (a.i(0), a.i(1), a.i(2), a.i(3));
    if !valid_xy(g, x, y) || !g.script.used(p) || !(1..=82).contains(&t) {
        return n(0);
    }
    n(g.script_add_building(x, y, p as u8, t as u16, ring) as i32)
}

fn add_building4(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    add_building(g, a, 4)
}

fn add_building_ex(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    add_building(g, a, 24)
}

fn buildings_amount(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, t, st) = (a.i(0), a.i(1), a.i(2));
    if !g.script.used(p) || !(1..=82).contains(&t) || !(0..=2).contains(&st) {
        return n(0);
    }
    let c = buildings_of(g, p, t)
        .into_iter()
        .filter(|&id| status_ok(g, id, st))
        .count();
    n(c as i32)
}

fn exists_building_in_area(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, t, x, y, r, st) = (a.i(0), a.i(1), a.i(2), a.i(3), a.i(4), a.i_or(5, 1));
    if !(1..=g.script.players() as i32).contains(&p) || !valid_xy(g, x, y) {
        return n(0);
    }
    let c = Pos::new(x, y);
    let found = buildings_of(g, p, t)
        .into_iter()
        .any(|id| g.entities.get(id).is_some_and(|e| e.pos.dist(c) <= r) && status_ok(g, id, st));
    b(found)
}

fn is_working_area(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, t, x, y) = (a.i(0), a.i(1), a.i(2), a.i(3));
    let c = Pos::new(x, y);
    let found = buildings_of(g, p, t).into_iter().any(|id| {
        let (Some(e), Some(bd)) = (g.entities.get(id), g.entities.building(id)) else {
            return false;
        };
        let radius = g
            .building_info(e.tribe, bd.btype)
            .map_or(0, |i| i.working_area_radius);
        let centre = e.pos.offset(bd.work_center.0, bd.work_center.1);
        radius > 0 && centre.dist(c) <= radius
    });
    b(found)
}

fn get_first_building(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(buildings_of(g, a.i(0), a.i(1))
        .first()
        .copied()
        .unwrap_or(0) as i32)
}

fn is_live_building(g: &Game, id: i32) -> bool {
    (1..65536).contains(&id)
        && g.entities
            .get(id as Id)
            .is_some_and(|e| e.alive && matches!(e.kind, Kind::Building(_)))
}

fn crush_building(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let id = a.i(0);
    if is_live_building(g, id) {
        g.demolish(id as Id, true);
    }
    none()
}

fn delete_building(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (id, mode) = (a.i(0), a.i(1));
    if is_live_building(g, id) && (0..=2).contains(&mode) {
        g.demolish(id as Id, mode == 1);
        if mode == 0 {
            // (it is simply gone, without dust and noise)
            g.falls.pop();
        }
    }
    none()
}

fn check_inhabitants(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let list = buildings_of(g, a.i(0), a.i(1));
    b(!list.is_empty() && list.iter().all(|&id| g.building_inhabited(id)))
}

fn inhabitant_amount(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let mut sum = 0;
    for id in buildings_of(g, a.i(0), a.i(1)) {
        let Some(e) = g.entities.get(id) else {
            continue;
        };
        let Some(bd) = g.entities.building(id) else {
            continue;
        };
        if g.is_military_type(e.tribe, bd.btype) {
            // Soldier counters: one soldier per occupied building for now.
            sum += g.building_inhabited(id) as i32;
        } else if bd.worker == 0 {
            // As implemented in the original: counts buildings *without*
            // an inhabitant (quirk 5).
            sum += 1;
        }
    }
    n(sum)
}

// ---------------------------------------------------------------- Settlers

fn add_settlers(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (x, y, p, t, cnt) = (a.i(0), a.i(1), a.i(2), a.i(3), a.i(4));
    if !valid_xy(g, x, y)
        || !g.script.used(p)
        || !(1..=66).contains(&t)
        || !(1..=1000).contains(&cnt)
    {
        return none();
    }
    let mut left = cnt;
    for e in Spiral::get().entries.iter().take(20000) {
        if left == 0 {
            break;
        }
        let c = Pos::new(x + e.dx as i32, y + e.dy as i32);
        if !g.world.inside(c) {
            continue;
        }
        let i = g.world.idx(c);
        if g.world.map_obj[i] != 0
            || g.world.flags[i] & (flag::BLOCKED | flag::BUILDING | flag::DIG | flag::WORK) != 0
        {
            continue;
        }
        let Some(id) = g.spawn_settler(p as u8, t as u16, c) else {
            break; // entity limit
        };
        if crate::military::is_unit(t as u16) {
            g.make_unit(id);
            // announced to a computer player as a "new unit" (AI.NewSquad)
            let w = crate::military::warrior_type(t as u16);
            if w != 0 && w != crate::military::wt::DOOR && g.script.is_computer(p) {
                g.script_new_unit(p as u8, id);
            }
        }
        left -= 1;
    }
    none()
}

fn settlers_amount(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, t) = (a.i(0), a.i(1));
    if !(1..=g.script.players() as i32).contains(&p) || t < 0 {
        return n(0);
    }
    n(g.count_settlers(p as u8, t as u16) as i32)
}

const ANY_SETTLER: i32 = 1094;

fn settlers_in_area(g: &Game, p: i32, t: i32, x: i32, y: i32, r: i32) -> Vec<Id> {
    g.spiral_area(x, y, r)
        .into_iter()
        .filter_map(|c| settler_at(g, c))
        .filter(|&id| {
            let e = g.entities.get(id).unwrap();
            let s = g.entities.settler(id).unwrap();
            (p == -1 || e.owner as i32 == p) && (t == ANY_SETTLER || t == -1 || s.stype as i32 == t)
        })
        .collect()
}

fn settlers_amount_in_area(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, t, x, y, r) = (a.i(0), a.i(1), a.i(2), a.i(3), a.i(4));
    if !(1..=g.script.players() as i32).contains(&p) || !valid_xy(g, x, y) || t == -1 {
        return n(0);
    }
    let r = r.clamp(0, 74);
    // whoever asks for anybody gets the doors of the towers counted too
    let doors = |c: &Pos| {
        let id = g.world.map_obj[g.world.idx(*c)];
        g.entities.settler(id).is_some_and(|s| s.stype == crate::military::DOOR_TYPE)
            && g.entities.get(id).is_some_and(|e| e.alive && e.owner as i32 == p)
    };
    let doors = if t == ANY_SETTLER { g.spiral_area(x, y, r).iter().filter(|c| doors(c)).count() } else { 0 };
    n((settlers_in_area(g, p, t, x, y, r).len() + doors) as i32)
}

fn settlers_amount_in_sector(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, t, sector) = (a.i(0), a.i(1), a.i(2));
    let Some(tiling) = g.tiling.as_ref() else {
        return n(0);
    };
    let c = g
        .entities
        .of(u8::try_from(p).unwrap_or(0))
        .filter(|e| {
            e.alive
                && e.owner as i32 == p
                && matches!(&e.kind, Kind::Settler(s) if s.stype as i32 == t)
                && tiling.sector(&g.world, e.pos) as i32 == sector
        })
        .count();
    n(c as i32)
}

fn settlers_kill(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let id = a.i(0);
    if (1..65536).contains(&id) && g.entities.settler(id as Id).is_some() {
        kill_settler(g, id as Id, true);
    }
    none()
}

fn kill_selectable(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, t, x, y, r) = (a.i(0), a.i(1), a.i(2), a.i(3), a.i(4));
    if !(p == -1 || g.script.used(p)) || !(t == -1 || (1..=66).contains(&t)) || !valid_r(r) {
        return none();
    }
    if !valid_xy(g, x, y) {
        return none();
    }
    let visible = a.i(5) != 0;
    for id in settlers_in_area(g, p, t, x, y, r) {
        kill_settler(g, id, visible);
    }
    none()
}

fn set_health_in_area(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, t, x, y, r, hp) = (a.i(0), a.i(1), a.i(2), a.i(3), a.i(4), a.i(5));
    if !valid_xy(g, x, y) || !valid_r(r) {
        return none();
    }
    for id in settlers_in_area(g, p, t, x, y, r) {
        if let Some(e) = g.entities.get_mut(id) {
            e.health = hp.max(0);
        }
    }
    none()
}

// ---------------------------------------------------------------- Goods

fn add_pile_ex(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (x, y, good, cnt) = (a.i(0), a.i(1), a.i(2), a.i(3));
    if !valid_xy(g, x, y) || !(1..=42).contains(&good) || !(1..=8).contains(&cnt) {
        return none();
    }
    let mut left = cnt as u8;
    let limit = g.numbers().pile as u8;
    for e in Spiral::get().entries.iter() {
        if left == 0 {
            break;
        }
        let c = Pos::new(x + e.dx as i32, y + e.dy as i32);
        if !g.world.inside(c) {
            continue;
        }
        let i = g.world.idx(c);
        let owner = g.world.owner[i];
        let gd = convert_good(if owner == 0 { 255 } else { g.tribe_of(owner) }, good as u8);
        let pid = g.world.pile[i];
        if pid != 0 {
            if let Some(pl) = g.entities.pile_mut(pid) {
                if pl.role == PileRole::Anywhere && pl.good == gd && pl.has_space(limit) {
                    let k = left.min(limit - pl.amount - pl.coming);
                    pl.amount += k;
                    left -= k;
                }
            }
            continue;
        }
        if g.world.deco[i] != 0
            || g.world.map_obj[i] != 0
            || ground::is_water(g.world.ground[i])
            || g.world.flags[i]
                & (flag::BLOCKED | flag::BUILDING | flag::DIG | flag::WORK | flag::REPELLING)
                != 0
        {
            continue;
        }
        let k = left.min(limit);
        if g.create_pile(c, gd, k, PileRole::Anywhere, 0).is_some() {
            left -= k;
        }
    }
    none()
}

fn goods_amount(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, good) = (a.i(0), a.i(1));
    if !g.script.used(p) || !(1..=42).contains(&good) {
        return n(0);
    }
    n(g.stock(p as u8).get(good as usize).copied().unwrap_or(0) as i32)
}

fn goods_in_area(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, good, x, y, r) = (a.i(0), a.i(1), a.i(2), a.i(3), a.i(4));
    if !(p == -1 || g.script.used(p)) || !(good == -1 || (1..=42).contains(&good)) || !valid_r(r) {
        return n(0);
    }
    if !valid_xy(g, x, y) {
        return n(0);
    }
    let mut sum = 0;
    for c in g.spiral_area(x, y, r) {
        let i = g.world.idx(c);
        if p != -1 && g.world.owner[i] as i32 != p {
            continue;
        }
        if let Some(pl) = g.entities.pile(g.world.pile[i]) {
            if good == -1 || pl.good as i32 == good {
                sum += pl.amount as i32;
            }
        }
    }
    n(sum)
}

fn goods_delete(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (x, y, r, good) = (a.i(0), a.i(1), a.i(2), a.i(3));
    if !(1..=42).contains(&good) || !valid_r(r) || !valid_xy(g, x, y) {
        return none();
    }
    for c in g.spiral_area(x, y, r) {
        let pid = g.world.pile[g.world.idx(c)];
        let mut remove = false;
        if let Some(pl) = g.entities.pile_mut(pid) {
            if pl.good as i32 == good {
                pl.amount = pl.leaving;
                remove = pl.amount == 0 && pl.coming == 0 && pl.role == PileRole::Anywhere;
            }
        }
        if remove {
            g.remove_pile(pid);
        }
    }
    none()
}

// ---------------------------------------------------------------- Vehicles (vehicle.rs)

/// Script vehicle type: 1..5, `FOUNDATION_CART` (1030) → cart.
fn vehicle_type(t: i32) -> Option<u8> {
    match t {
        crate::vehicle::vt::FOUNDATION_CART => Some(crate::vehicle::vt::CART),
        1..=5 => Some(t as u8),
        _ => None,
    }
}

fn add_vehicle(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (x, y, p, t, dir, ammo) = (a.i(0), a.i(1), a.i(2), a.i(3), a.i_or(4, -1), a.i(5));
    let foundation = t == crate::vehicle::vt::FOUNDATION_CART;
    let Some(t) = vehicle_type(t) else {
        return n(0);
    };
    if !valid_xy(g, x, y) || !g.script.used(p) {
        return n(0);
    }
    let at = Pos::new(x, y);
    if !g.vehicle_fits_at(t, at) {
        return n(0);
    }
    let Some(id) = g.add_vehicle(p as u8, t, at, dir) else {
        return n(0);
    };
    if foundation {
        g.make_foundation_cart(id);
    }
    if a.i(6) == 1 && crate::vehicle::is_ship(t) {
        g.script_new_ship(p as u8, id);
    }
    if crate::vehicle::is_armed(t) && ammo > 0 {
        let max = g.max_ammo(id).max(1);
        if let Some(v) = g.entities.vehicle_mut(id) {
            v.ammo = (ammo as u16).min(max);
        }
    }
    n(id as i32)
}

fn add_wheeler_to_ferry(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (f, t) = (a.i(0), a.i(1));
    let foundation = t == crate::vehicle::vt::FOUNDATION_CART;
    if let Some(t) = vehicle_type(t).filter(|&t| crate::vehicle::is_wheeler(t)) {
        if (7..65536).contains(&f) {
            if let Some(id) = g.add_wheeler_to_ferry(f as Id, t) {
                if foundation {
                    g.make_foundation_cart(id);
                }
            }
        }
    }
    none()
}

fn add_settlers_to_ferry(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (f, t, cnt) = (a.i(0), a.i(1), a.i(2));
    if (7..65536).contains(&f) && (1..=66).contains(&t) {
        g.add_settlers_to_ferry(f as Id, t as u16, cnt);
    }
    none()
}

fn vehicles_amount(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, t, status) = (a.i(0), a.i(1), a.i(2).clamp(0, 2));
    match vehicle_type(t) {
        Some(t) if g.script.used(p) => n(g.vehicle_amount(p as u8, t, status) as i32),
        _ => n(0),
    }
}

/// p's live vehicles of type `t` standing (centre cell) on the map.
fn vehicles_on_map(g: &Game, p: i32, t: u8) -> Vec<(Id, Pos)> {
    g.vehicles_of(p as u8)
        .into_iter()
        .filter_map(|id| {
            let v = g.entities.vehicle(id)?;
            (v.vtype == t && v.aboard == 0).then(|| (id, g.entities.get(id).unwrap().pos))
        })
        .collect()
}

fn vehicles_in_area(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, t, x, y, r) = (a.i(0), a.i(1), a.i(2), a.i(3), a.i(4));
    let Some(t) = vehicle_type(t) else {
        return n(0);
    };
    if !g.script.used(p) || !valid_xy(g, x, y) || !(0..=50).contains(&r) {
        return n(0);
    }
    let c = Pos::new(x, y);
    n(vehicles_on_map(g, p, t)
        .iter()
        .filter(|(_, q)| q.dist(c) <= r)
        .count() as i32)
}

fn vehicles_in_sector(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, t, sector) = (a.i(0), a.i(1), a.i(2));
    let Some(t) = vehicle_type(t) else {
        return n(0);
    };
    if !g.script.used(p) || g.tiling.is_none() {
        return n(0);
    }
    let tiling = g.tiling();
    n(vehicles_on_map(g, p, t)
        .iter()
        .filter(|(_, q)| tiling.sector(&g.world, *q) as i32 == sector)
        .count() as i32)
}

fn ferry_cargo(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, x, y, r) = (a.i(0), a.i(1), a.i(2), a.i(3));
    if !g.script.used(p) || r <= 0 {
        return vec![Value::Num(0.0); 6];
    }
    g.ferry_cargo_in_area(p as u8, Pos::new(x, y), r)
        .iter()
        .map(|&c| Value::Num(c as f64))
        .collect()
}

fn kill_vehicles(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, t, x, y, r) = (a.i(0), a.i(1), a.i(2), a.i(3), a.i(4));
    let Some(t) = vehicle_type(t) else {
        return none();
    };
    if !g.script.used(p) || !valid_xy(g, x, y) || !(0..=50).contains(&r) {
        return none();
    }
    let area: std::collections::BTreeSet<Pos> = g.spiral_area(x, y, r).into_iter().collect();
    for (id, q) in vehicles_on_map(g, p, t) {
        if area.contains(&q) {
            g.destroy_vehicle(id, 0);
        }
    }
    none()
}

fn vehicle_health(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let c = Pos::new(a.i(0), a.i(1));
    if !g.world.inside(c) {
        return n(-1);
    }
    let o = g.world.map_obj[g.world.idx(c)];
    match g.entities.get(o) {
        Some(e) if e.alive && matches!(e.kind, Kind::Vehicle(_)) => n(e.health),
        _ => n(-1),
    }
}

fn building_target(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let id = a.i(0);
    if !(7..65536).contains(&id) {
        return n(0);
    }
    n(g.trade_target(id as Id) as i32)
}

// ---------------------------------------------------------------- Magic

fn cast_spell(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, race, spell, x, y) = (a.i(0), a.i(1), a.i(2), a.i(3), a.i(4));
    if !g.script.used(p) || race >= 5 || !(0..=7).contains(&spell) || !valid_xy(g, x, y) {
        return n(-1);
    }
    let tribe = if race < 0 {
        g.tribe_of(p as u8)
    } else {
        race as u8
    };
    let at = Pos::new(x, y);
    // Free of mana and without a priest; counters and event follow, if it did anything.
    if g.cast_effect(0, p as u8, tribe, spell as u8, at) == 0 {
        return n(0);
    }
    if let Some(mp) = g.mil_player(p as u8) {
        if let Some(c) = mp.spell_casts.get_mut(spell as usize) {
            *c += 1;
        }
    }
    g.mil.events.push(crate::military::MilEvent::Spell {
        player: p as u8,
        spell: spell as u8,
        at,
    });
    spell_cast(g, p as u8, spell as u8, at);
    n(1)
}

fn current_mana(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let p = a.i(0);
    if !g.script.used(p) {
        return n(0);
    }
    n(g.players[p as usize - 1].mana as i32)
}

fn change_mana(g: &mut Game, a: &A, sign: i64) -> Vec<Value> {
    let (p, m) = (a.i(0), a.i(1));
    // `p − 1 < N` as unsigned: p = 0 is accepted (slot 0, no player).
    if p < 0 || p > g.script.players() as i32 || m <= 0 || p == 0 {
        return none();
    }
    let pl = &mut g.players[p as usize - 1];
    pl.mana = (pl.mana as i64 + sign * m as i64).clamp(0, u32::MAX as i64) as u32;
    none()
}

fn increase_mana(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    change_mana(g, a, 1)
}

fn decrease_mana(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    change_mana(g, a, -1)
}

// ---------------------------------------------------------------- Map

fn ring_free(g: &Game, x: i32, y: i32, mask: u8) -> bool {
    g.spiral_area(x, y, 3).iter().all(|&c| {
        let i = g.world.idx(c);
        g.world.deco[i] == 0 && g.world.flags[i] & mask == 0
    })
}

fn place_object(g: &mut Game, c: Pos, obj: u16) {
    let i = g.world.idx(c);
    g.world.deco[i] = obj;
    g.world.deco_stage[i] = 3;
    if crate::nature::is_tree(obj) {
        g.world.resource[i] = crate::nature::RES_WOOD | 1;
    }
    g.world.deco_version += 1;
    g.mark_object(c, obj);
}

fn remove_object(g: &mut Game, c: Pos) {
    let i = g.world.idx(c);
    let obj = g.world.deco[i];
    if obj == 0 {
        return;
    }
    g.world.deco[i] = 0;
    if matches!(g.world.resource[i] >> 4, 6 | 7) {
        g.world.resource[i] = 0;
    }
    g.world.deco_version += 1;
    g.unmark_object(c, obj);
}

fn add_deco_object(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (x, y, t) = (a.i(0), a.i(1), a.i(2));
    if !valid_xy(g, x, y) || !(1..=290).contains(&t) {
        return none();
    }
    let mask = flag::BLOCKED | flag::BUILDING | flag::DIG | flag::WORK | flag::DECO;
    if ring_free(g, x, y, mask) {
        place_object(g, Pos::new(x, y), t as u16);
    }
    none()
}

fn delete_deco_object(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (x, y, r) = (a.i(0), a.i(1), a.i(2));
    if !valid_xy(g, x, y) || !valid_r(r) {
        return none();
    }
    for c in g.spiral_area(x, y, r) {
        if g.world.flag(c, flag::DECO) {
            remove_object(g, c);
        }
    }
    none()
}

fn add_reef(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (x, y, mut t) = (a.i(0), a.i(1), a.i(2));
    t = match t {
        108 => 107,
        110 => 109,
        t => t,
    };
    if !valid_xy(g, x, y) || !(1..=290).contains(&t) {
        return none();
    }
    let mask = flag::BUILDING | flag::DIG | flag::WORK | flag::DECO;
    if ring_free(g, x, y, mask) {
        let c = Pos::new(x, y);
        place_object(g, c, t as u16);
        g.world.note_ground(g.world.idx(c));
    }
    none()
}

fn delete_reef(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (x, y) = (a.i(0), a.i(1));
    if valid_xy(g, x, y) {
        let c = Pos::new(x, y);
        if (107..=110).contains(&g.world.deco[g.world.idx(c)]) {
            remove_object(g, c);
            g.world.note_ground(g.world.idx(c));
        }
    }
    none()
}

fn map_size(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    n(g.world.w.max(g.world.h))
}

fn set_screen_pos(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    g.script
        .outbox
        .push(ScriptOutput::ScreenPos(a.i(0), a.i(1)));
    none()
}

// ---------------------------------------------------------------- Effects, Sounds

fn add_effect(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (effect, sound, x, y, delay) = (a.i(0), a.i(1), a.i(2), a.i(3), a.i(4));
    if (0..=85).contains(&effect) && valid_xy(g, x, y) {
        let sound = if (0..=108).contains(&sound) {
            sound
        } else {
            -1
        };
        g.script.outbox.push(ScriptOutput::Effect {
            effect,
            sound,
            x,
            y,
            delay,
        });
    }
    none()
}

fn play_sound(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let id = a.i(0);
    if (0..109).contains(&id) {
        g.script.outbox.push(ScriptOutput::Sound(id));
    }
    none()
}

// ---------------------------------------------------------------- Statistic

fn spells_cast(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, s) = (a.i(0), a.i(1));
    if !g.script.used(p) || !(0..=7).contains(&s) {
        return n(0);
    }
    let c = g
        .mil
        .players
        .get(p as usize - 1)
        .and_then(|m| m.spell_casts.get(s as usize).copied())
        .unwrap_or(0);
    n(c as i32)
}

fn units_destroyed(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let p = a.i(0);
    if !g.script.used(p) {
        return n(0);
    }
    n(g.mil.players.get(p as usize - 1).map_or(0, |m| m.kills) as i32)
}

fn mana_collected(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let p = a.i(0);
    if !g.script.used(p) {
        return n(0);
    }
    n(g.players[p as usize - 1].mana_total as i32)
}

fn land_owned(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let p = a.i(0);
    if !g.script.used(p) {
        return n(0);
    }
    let (mut land, mut owned) = (0u64, 0u64);
    for i in 0..g.world.cells() {
        if !ground::is_water(g.world.ground[i]) {
            land += 1;
            if g.world.owner[i] as i32 == p {
                owned += 1;
            }
        }
    }
    if land == 0 {
        return n(0);
    }
    vec![Value::Num(owned as f64 * 100.0 / land as f64)]
}

// ---------------------------------------------------------------- Tutorial

fn tut_show_text(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    if let Some(name) = a.s(0) {
        g.script
            .outbox
            .push(ScriptOutput::TutorialText { name, line: a.i(1) });
    }
    none()
}

fn tut_won(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    g.team_won(1, None, None);
    none()
}

fn tut_exit(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    g.script.exit_requested = true;
    g.script.outbox.push(ScriptOutput::Exit);
    none()
}

fn tut_set_marker(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    g.script
        .outbox
        .push(ScriptOutput::Marker(Some((a.i(0), a.i(1)))));
    none()
}

fn tut_clear_marker(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    g.script.outbox.push(ScriptOutput::Marker(None));
    none()
}

fn tut_set_cursor(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    g.script
        .outbox
        .push(ScriptOutput::WorldCursor(Some((a.i(0), a.i(1)))));
    none()
}

fn tut_delete_cursor(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    g.script.outbox.push(ScriptOutput::WorldCursor(None));
    none()
}

fn tut_set_zoom(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let z = a.i(0);
    if (1..=99).contains(&z) {
        g.script.outbox.push(ScriptOutput::Zoom(z));
    }
    none()
}

fn tut_press_button(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (d, c) = (a.i(0), a.i(1));
    if (0..=77).contains(&d) && (1..=2955).contains(&c) {
        g.script.outbox.push(ScriptOutput::PressButton(d, c));
    }
    none()
}

fn controls(a: &A) -> Vec<i32> {
    (0..a.len()).map(|k| a.i(k)).collect()
}

fn tut_disable_except(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    g.script
        .outbox
        .push(ScriptOutput::EnableOnly(Some(controls(a))));
    none()
}

/// `EnableControls`, and `DisableControls` which behaves the same.
fn tut_enable_controls(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    g.script
        .outbox
        .push(ScriptOutput::EnableControls(controls(a)));
    none()
}

fn tut_enable_all(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    g.script.outbox.push(ScriptOutput::EnableOnly(None));
    none()
}

fn tut_select_next(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let t = a.i(0);
    if (1..=82).contains(&t) {
        g.script.outbox.push(ScriptOutput::SelectNextBuilding(t));
    }
    none()
}

fn tut_rwm(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    g.script.outbox.push(ScriptOutput::RevealMap(a.i(0) == 1));
    none()
}

// ---------------------------------------------------------------- AI

fn ai_set_player_var(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let p = a.i(0);
    let Some(name) = a.s(1) else { return none() };
    if !(0..=g.players.len().max(8) as i32).contains(&p) {
        return none();
    }
    // missing values repeat the previous one; negative or non-numbers → ignored
    let mut vals = [a.i(2), a.i_or(3, a.i(2)), 0];
    vals[2] = a.i_or(4, vals[1]);
    let numeric = (2..a.len().min(5)).all(|k| a.v(k).to_num().is_some());
    if a.len() < 3 || !numeric || vals.iter().any(|&v| v < 0) {
        return none();
    }
    g.ai_set_var(p as u8, &name, vals);
    let targets: Vec<u8> = if p == 0 {
        (1..=g.script.players()).collect()
    } else {
        vec![p as u8]
    };
    for q in targets {
        g.script.ai_vars.insert((q, name.clone()), vals);
    }
    none()
}

fn ai_deactivate_all(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    for v in g.script.ai_off.iter_mut() {
        *v = true;
    }
    for p in 1..=g.players.len() as u8 {
        g.set_ai(p, 0);
    }
    none()
}

fn is_player(p: i32) -> bool {
    (1..=crate::MAX_PLAYERS as i32).contains(&p)
}

fn ai_attack_now(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, target, n) = (a.i(0), a.i(1), a.i(2));
    if is_player(p) && (target == 0 || is_player(target)) {
        g.ai_attack_now(p as u8, target as u8, n.max(0) as u32);
    }
    none()
}

fn ai_new_squad(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, cmd) = (a.i(0), a.i(1));
    if is_player(p) {
        let to = (a.len() >= 4).then(|| Pos::new(a.i(2), a.i(3)));
        g.ai_new_squad(p as u8, cmd, to);
    }
    none()
}

fn ai_set_flag_bits(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let p = a.i(0);
    if is_player(p) {
        g.ai_flag_bits(p as u8, a.i(1) as u32, 0);
    }
    none()
}

fn ai_clear_flag_bits(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let p = a.i(0);
    if is_player(p) {
        g.ai_flag_bits(p as u8, 0, a.i(1) as u32);
    }
    none()
}

// ---------------------------------------------------------------- dbg / Debug

fn dbg_stm(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    if let Some(t) = a.s(0) {
        g.script.outbox.push(ScriptOutput::Literal(t));
    }
    none()
}

fn dbg_ai(g: &mut Game, a: &A, off: bool) -> Vec<Value> {
    let p = a.i(0);
    if let Some(v) = usize::try_from(p).ok().filter(|&p| p > 0).and_then(|p| g.script.ai_off.get_mut(p)) {
        *v = off;
    }
    none()
}

fn dbg_aioff(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    dbg_ai(g, a, true)
}

fn dbg_aion(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    dbg_ai(g, a, false)
}

// ---------------------------------------------------------------- the table

/// (table, name, function); "" = global. Append only (saved ids).
pub static API: &[(&str, &str, ApiFn)] = &[
    ("", "reg_func", reg_func),
    ("", "request_event", request_event),
    ("", "request_events", request_events),
    ("", "unrequest_event", unrequest_event),
    ("", "unrequest_events", unrequest_events),
    ("", "_ERRORMESSAGE", error_message),
    // Game
    ("Game", "Time", game_time),
    ("Game", "Random", game_random),
    ("Game", "Random100", game_random100),
    ("Game", "GetDifficulty", get_difficulty),
    ("Game", "LocalPlayer", local_player),
    ("Game", "NumberOfPlayers", number_of_players),
    ("Game", "PlayerRace", player_race),
    ("Game", "ShowText", show_text),
    ("Game", "ShowClock", show_clock),
    ("Game", "HasPlayerLost", has_player_lost),
    ("Game", "PlayerLost", player_lost),
    ("Game", "EnemyPlayersLost", enemy_players_lost),
    ("Game", "DefaultPlayerLostCheck", default_player_lost_check),
    (
        "Game",
        "DefaultPlayersLostCheck",
        default_players_lost_check,
    ),
    ("Game", "DefaultGameEndCheck", default_game_end_check),
    (
        "Game",
        "DisableLastNPlayersInStatistic",
        disable_last_n_players,
    ),
    ("Game", "FindAnyUnit", find_any_unit),
    ("Game", "IsAreaOwned", is_area_owned),
    ("Game", "IsAreaDarkLand", is_area_dark_land),
    ("Game", "IsAreaGreen", is_area_green),
    ("Game", "GetAmountOfTreesInArea", trees_in_area),
    (
        "Game",
        "GetNumberOfSquaresWithDarkLand",
        squares_with_dark_land,
    ),
    ("Game", "ArePlayerAreasConnected", areas_connected),
    ("Game", "SetFightingStrength", set_fighting_strength),
    ("Game", "GetOffenceFightingStrength", offence_strength),
    ("Game", "ResetFogging", reset_fogging),
    ("Game", "SetAlliesDontRevealFog", allies_dont_reveal),
    ("Game", "EnableLandExploredCheck", land_explored_check),
    ("Game", "IsAlmostAllLandExplored", land_explored),
    ("Game", "SetConfigVar", nop),
    // Buildings
    ("Buildings", "AddBuilding", add_building4),
    ("Buildings", "AddBuildingEx", add_building_ex),
    ("Buildings", "Amount", buildings_amount),
    ("Buildings", "ExistsBuildingInArea", exists_building_in_area),
    ("Buildings", "ExistsNearPt", exists_building_in_area),
    ("Buildings", "IsWorkingArea", is_working_area),
    ("Buildings", "WaNearPt", is_working_area),
    ("Buildings", "GetFirstBuilding", get_first_building),
    ("Buildings", "CrushBuilding", crush_building),
    ("Buildings", "Delete", delete_building),
    ("Buildings", "IsSelected", zero),
    ("Buildings", "CheckBuildingInhabitants", check_inhabitants),
    ("Buildings", "GetInhabitantAmount", inhabitant_amount),
    ("Buildings", "GetTarget", building_target),
    // Settlers
    ("Settlers", "AddSettlers", add_settlers),
    ("Settlers", "AddSettlersToFerry", add_settlers_to_ferry),
    ("Settlers", "Amount", settlers_amount),
    ("Settlers", "AmountInArea", settlers_amount_in_area),
    ("Settlers", "AmountInSector", settlers_amount_in_sector),
    ("Settlers", "Kill", settlers_kill),
    ("Settlers", "KillSelectableSettlers", kill_selectable),
    ("Settlers", "SetHealthInArea", set_health_in_area),
    ("Settlers", "IsSelected", zero),
    ("Settlers", "ProductionAmount", zero),
    // Goods
    ("Goods", "AddPileEx", add_pile_ex),
    ("Goods", "Amount", goods_amount),
    ("Goods", "GetAmountInArea", goods_in_area),
    ("Goods", "Delete", goods_delete),
    // Vehicles
    ("Vehicles", "AddVehicle", add_vehicle),
    ("Vehicles", "AddWheelerToFerry", add_wheeler_to_ferry),
    ("Vehicles", "Amount", vehicles_amount),
    ("Vehicles", "AmountInArea", vehicles_in_area),
    ("Vehicles", "AmountInSector", vehicles_in_sector),
    ("Vehicles", "GetFerryCargoInArea", ferry_cargo),
    ("Vehicles", "KillVehicles", kill_vehicles),
    ("Vehicles", "IsSelected", zero),
    ("Vehicles", "GetHealth", vehicle_health),
    // Magic
    ("Magic", "CastSpell", cast_spell),
    ("Magic", "CurrentManaAmount", current_mana),
    ("Magic", "IncreaseMana", increase_mana),
    ("Magic", "DecreaseMana", decrease_mana),
    ("Magic", "DbgPrt", nop),
    // Map
    ("Map", "AddDecoObject", add_deco_object),
    ("Map", "DeleteDecoObject", delete_deco_object),
    ("Map", "AddReef", add_reef),
    ("Map", "DeleteReef", delete_reef),
    ("Map", "Width", map_size),
    ("Map", "Height", map_size),
    ("Map", "SetScreenPos", set_screen_pos),
    ("Map", "PointIsOnScreen", zero),
    // Effects, Sounds
    ("Effects", "AddEffect", add_effect),
    ("Sounds", "PlaySound", play_sound),
    // Statistic
    ("Statistic", "UnitsDestroyed", units_destroyed),
    ("Statistic", "SpellsCast", spells_cast),
    (
        "Statistic",
        "MushroomFarmsDestroyed",
        crate::dark::script::farms_destroyed,
    ),
    (
        "Statistic",
        "ServantsFreed",
        crate::dark::script::servants_freed,
    ),
    ("Statistic", "ManaCollected", mana_collected),
    ("Statistic", "LandOwnedByPlayer", land_owned),
    ("Statistic", "BuildingsCaptured", zero),
    ("Statistic", "GoodsProduced", zero),
    // Tutorial
    ("Tutorial", "ShowText", tut_show_text),
    ("Tutorial", "Won", tut_won),
    ("Tutorial", "Exit", tut_exit),
    ("Tutorial", "SetMarker", tut_set_marker),
    ("Tutorial", "ClearMarker", tut_clear_marker),
    ("Tutorial", "SetWorldCursor", tut_set_cursor),
    ("Tutorial", "DeleteWorldCursor", tut_delete_cursor),
    ("Tutorial", "SetZoom", tut_set_zoom),
    ("Tutorial", "GetCurrentZoomFactor", zero),
    ("Tutorial", "PressButton", tut_press_button),
    ("Tutorial", "DisableExcept", tut_disable_except),
    ("Tutorial", "EnableControls", tut_enable_controls),
    ("Tutorial", "DisableControls", tut_enable_controls),
    ("Tutorial", "EnableAllControls", tut_enable_all),
    ("Tutorial", "SelectNextBuilding", tut_select_next),
    ("Tutorial", "RWM", tut_rwm),
    // DarkTribe (dark/script.rs)
    (
        "DarkTribe",
        "AddManakopter",
        crate::dark::script::add_manakopter,
    ),
    ("DarkTribe", "FlyTo", crate::dark::script::fly_to),
    ("DarkTribe", "CreateCrew", crate::dark::script::create_crew),
    ("DarkTribe", "LeaveMk", crate::dark::script::leave_mk),
    // AI
    ("AI", "SetPlayerVar", ai_set_player_var),
    ("AI", "AttackNow", ai_attack_now),
    ("AI", "NewSquad", ai_new_squad),
    (
        "AI",
        "DarkTribeUseShamans",
        crate::dark::script::use_shamans,
    ),
    (
        "AI",
        "DarkTribeUseDarkGardeners",
        crate::dark::script::use_gardeners,
    ),
    (
        "AI",
        "DarkTribeDbgIgnoreFighters",
        crate::dark::script::ignore_fighters,
    ),
    ("AI", "SetFlagBits", ai_set_flag_bits),
    ("AI", "ClearFlagBits", ai_clear_flag_bits),
    ("AI", "GuardRegion", nop),
    ("AI", "CastGratisSpell", nop),
    ("AI", "DeactivateAllPlayerAIs", ai_deactivate_all),
    ("AI", "DefineRegion", nop),
    ("AI", "DbgTst", nop),
    ("AI", "DbgSaveCfgVars", nop),
    ("AI", "DbgPrt", nop),
    // dbg (short aliases) and Debug
    ("dbg", "stm", dbg_stm),
    ("dbg", "aioff", dbg_aioff),
    ("dbg", "aion", dbg_aion),
    ("dbg", "deactivateai", dbg_aioff),
    ("dbg", "activateai", dbg_aion),
    ("dbg", "pi", nop),
    ("dbg", "tp", nop),
    ("dbg", "af", nop),
    ("dbg", "av", nop),
    ("dbg", "cg", nop),
    ("dbg", "dawc", nop),
    ("dbg", "db", nop),
    ("dbg", "de", nop),
    ("dbg", "dt", nop),
    ("dbg", "fe", nop),
    ("dbg", "ods", nop),
    ("dbg", "ol", nop),
    ("dbg", "oom", nop),
    ("dbg", "pcb", nop),
    ("dbg", "pfs", nop),
    ("dbg", "pmm", nop),
    ("dbg", "ptm", nop),
    ("dbg", "psu", nop),
    ("dbg", "rbi", nop),
    ("dbg", "sg", nop),
    ("dbg", "scv", nop),
    ("dbg", "sdl", squares_with_dark_land),
    ("dbg", "tpd", nop),
    ("dbg", "tst", nop),
    ("dbg", "clearblocking", nop),
    ("dbg", "setblocking", nop),
    ("dbg", "setkey", nop),
    ("dbg", "setborderstones", nop),
    ("dbg", "checkblocking", nop),
    ("dbg", "setboundingcircle", nop),
    ("dbg", "mcs", nop),
    ("dbg", "ae", nop),
    ("dbg", "aa", nop),
    ("dbg", "aan", nop),
    ("dbg", "scp", nop),
    ("dbg", "md", crate::dark::script::make_dark),
    ("dbg", "mg", crate::dark::script::make_green),
    ("dbg", "amk", crate::dark::script::add_manakopter),
    ("Debug", "ShowTextMessage", dbg_stm),
    ("Debug", "DeactivateAI", dbg_aioff),
    ("Debug", "ActivateAI", dbg_aion),
    ("Debug", "AssertFailed", nop),
    ("Debug", "Error", nop),
    ("Debug", "PrintInt", nop),
    ("Debug", "TracePrint", nop),
    ("Debug", "FatalError", nop),
    ("Debug", "OutOfMemory", nop),
    ("Debug", "AccessViolation", nop),
    ("Debug", "Freeze", nop),
    ("Debug", "TerminateApplication", nop),
    ("Debug", "SendKey", nop),
    ("Debug", "OutputDebugString", nop),
    ("Debug", "DumpTable", nop),
    ("Debug", "MakeDark", crate::dark::script::make_dark),
    ("Debug", "MakeGreen", crate::dark::script::make_green),
];

/// Events raised by the logic (for other modules): a good arrived in a
/// building (event 17).
pub fn good_arrived(g: &mut Game, btype: u16, good: u8) {
    g.script_event(event::GOODARRIVE, &[i32::from(building::plain(btype)), good as i32, 1]);
}

/// A spell was cast (22): player, spell category, position.
pub fn spell_cast(g: &mut Game, player: u8, spell: u8, at: Pos) {
    g.script_event(
        event::MAGIC_SPELL_CAST,
        &[player as i32, spell as i32, at.x, at.y],
    );
}

/// A carrier became a specialist/worker or a soldier was recruited (18).
pub fn settler_changed_type(g: &mut Game, stype: u16) {
    g.script_event(event::SETTLER_CHANGE_TYPE, &[stype as i32]);
}
