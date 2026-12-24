// Copyright (C) 2002 - 2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The tables of the scripts to the data model.

use crate::files::clean;
use crate::loader::{Change, Collected, Loader, Unit};
use crate::model::*;
use crate::names::Names;
use crate::program::{
    self, AnimationId, Direction, ImmovableAction, Owner, SiteAction, WorkerAction,
};
use crate::tree::{Node, Res, Tree, Within, whole};

/// The kinds of units with a `new_…` function.
pub const KINDS: [&str; 18] = [
    "carrier",
    "constructionsite",
    "critter",
    "dismantlesite",
    "ferry",
    "immovable",
    "market",
    "militarysite",
    "productionsite",
    "resource",
    "ship",
    "soldier",
    "terrain",
    "trainingsite",
    "tribe",
    "ware",
    "warehouse",
    "worker",
];

/// Milliseconds per picture without `fps`.
const FRAME_TIME: u32 = 250;

fn limit(count: usize, what: &str, errors: &mut Vec<String>) {
    if count > usize::from(u16::MAX) {
        errors.push(format!("too many {what}"));
    }
}

/// Everything at once, and the scripts with the starting conditions of each
/// tribe. Problems go to the loader's lists.
pub fn build(loader: &mut Loader, mut collected: Collected) -> (Data, Vec<Vec<String>>) {
    collected.units.sort_by(|a, b| a.name.cmp(&b.name));
    let mut names = Names::default();
    for unit in &collected.units {
        let list = match &*unit.kind {
            "ware" => &mut names.wares,
            "worker" | "carrier" | "ferry" | "soldier" => &mut names.workers,
            "immovable" => &mut names.immovables,
            "ship" => &mut names.ships,
            "critter" => &mut names.critters,
            "terrain" => &mut names.terrains,
            "resource" => &mut names.resources,
            "tribe" => continue,
            _ => &mut names.buildings,
        };
        if list.last() == Some(&unit.name) {
            loader
                .errors
                .push(format!("'{}' is defined twice", unit.name));
        }
        list.push(unit.name.clone());
        names.attributes.extend(unit.attributes.iter().cloned());
    }
    names.attributes.sort();
    names.attributes.dedup();
    limit(collected.units.len(), "units", &mut loader.errors);
    limit(names.attributes.len(), "attributes", &mut loader.errors);

    let mut data = Data::default();
    let mut scripts = Vec::new();
    if !loader.errors.is_empty() {
        // The ids would be wrong from here on.
        return (data, scripts);
    }
    for unit in collected.units.iter().filter(|u| u.kind != "tribe") {
        let place = &unit.name;
        let result = add(&mut data, &names, unit, loader);
        if let Err(e) = result {
            loader
                .errors
                .push(format!("{place} ({}): {e}", unit.script));
            continue;
        }
        let mut unread = Vec::new();
        unit.table.unread(place, &mut unread);
        let unread = unread
            .into_iter()
            .map(|field| format!("{field}: unknown field"));
        loader.warnings.extend(unread);
    }
    if !loader.errors.is_empty() {
        return (data, scripts);
    }
    data.attributes = names.attributes.clone();
    for unit in collected.units.iter().filter(|u| u.kind == "tribe") {
        let info = collected.tribes.iter();
        let info = info
            .rev()
            .find(|t| t.0.str("name").as_deref() == Ok(&unit.name));
        let Some((info, addon)) = info else {
            continue;
        };
        match tribe(&names, unit, info, addon.clone(), loader) {
            Ok(tribe) => {
                data.tribes.push(tribe);
                match info.table("starting_conditions").and_then(Tree::strings) {
                    Ok(list) => scripts.push(list),
                    Err(e) => loader.errors.push(format!("tribe {}: {e}", unit.name)),
                }
            }
            Err(e) => loader.errors.push(format!("tribe {}: {e}", unit.name)),
        }
        for (table, place) in [(&unit.table, "tribe"), (info, "init.lua")] {
            let mut unread = Vec::new();
            table.unread(&format!("{} ({place})", unit.name), &mut unread);
            let unread = unread
                .into_iter()
                .map(|field| format!("{field}: unknown field"));
            loader.warnings.extend(unread);
        }
    }
    for change in &collected.changes {
        if let Err(e) = modify(&mut data, &names, change) {
            loader.errors.push(format!("{}: {e}", change.script));
        }
    }
    if let Some(table) = &collected.editor {
        match editor(&names, table) {
            Ok(editor) => data.editor = editor,
            Err(e) => loader.errors.push(format!("world/init.lua: {e}")),
        }
        let mut unread = Vec::new();
        table.unread("world/init.lua", &mut unread);
        let unread = unread
            .into_iter()
            .map(|field| format!("{field}: unknown field"));
        loader.warnings.extend(unread);
    }
    link(&mut data, &mut loader.errors);
    (data, scripts)
}

fn add(data: &mut Data, names: &Names, unit: &Unit, loader: &mut Loader) -> Res<()> {
    let table = &unit.table;
    match &*unit.kind {
        "ware" => data.wares.push(Ware {
            object: object(names, unit)?,
        }),
        "worker" => data.workers.push(worker(names, unit, WorkerKind::Worker)?),
        "carrier" => data.workers.push(worker(names, unit, WorkerKind::Carrier)?),
        "ferry" => data.workers.push(worker(names, unit, WorkerKind::Ferry)?),
        "soldier" => data.workers.push(worker(names, unit, WorkerKind::Soldier)?),
        "immovable" => data.immovables.push(immovable(names, unit)?),
        "ship" => data.ships.push(ship(names, unit)?),
        "critter" => data.critters.push(critter(names, unit)?),
        "terrain" => {
            let terrain = terrain(names, table, unit.addon)?;
            let same = data
                .terrains
                .iter()
                .find(|t| t.dither_layer == terrain.dither_layer);
            if let Some(same) = same {
                // The original stops here; which one lies above does not matter.
                let place = format!("{}: same dither layer as {}", terrain.name, same.name);
                loader.warnings.push(place);
            }
            data.terrains.push(terrain);
        }
        "resource" => data.resources.push(resource(table)?),
        _ => data.buildings.push(building(names, unit)?),
    }
    Ok(())
}

pub(crate) fn sound(table: &Tree) -> Res<Sound> {
    Ok(Sound {
        path: table.str("path")?,
        priority: program::percent(&table.str("priority")?)?,
        allow_multiple: table.opt_bool("allow_multiple")?.unwrap_or(false),
    })
}

/// The tables `animations` (one file per frame) and `spritesheets`.
pub fn animations(table: &Tree) -> Res<Vec<Animation>> {
    let folder = table.opt_str("animation_directory")?.unwrap_or_default();
    let mut out = Vec::new();
    for (key, sheet) in [("animations", false), ("spritesheets", true)] {
        let Some(list) = table.opt_table(key)? else {
            continue;
        };
        for (name, entry) in list.named_tables().within(key)? {
            let made = animation(name, entry, &folder, sheet);
            out.extend(made.within(&format!("{key}.{name}"))?);
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    match out.windows(2).find(|w| w[0].name == w[1].name) {
        Some(w) => Err(format!("animation '{}' exists twice", w[0].name)),
        None => Ok(out),
    }
}

fn animation(name: &str, table: &Tree, folder: &str, sheet: bool) -> Res<Vec<Animation>> {
    // Only used without a common folder, but often given anyway.
    let own = table.opt_str("directory")?;
    let folder = match (folder, own) {
        ("", Some(own)) => own,
        ("", None) => return Err("'animation_directory' is missing".into()),
        (common, _) => common.into(),
    };
    let base = table.opt_str("basename")?.unwrap_or_else(|| name.into());
    let mut file = format!("{folder}/{base}");
    // An old way to say the same: a list of the files.
    if let Some(files) = table.opt_table("pictures")? {
        let files = files.strings()?;
        let first = files.first().ok_or("no pictures")?;
        let stem = first.strip_suffix(".png").unwrap_or(first);
        let stem = stem.trim_end_matches(|c: char| c.is_ascii_digit() || c == '?');
        file = stem.strip_suffix('_').unwrap_or(stem).into();
    }
    let frames = match sheet {
        true => {
            let size = |name| Ok::<u32, String>(table.int(name, 1, 1000)? as u32);
            Frames::Sheet {
                frames: size("frames")?,
                columns: size("columns")?,
                rows: size("rows")?,
            }
        }
        false => Frames::Files,
    };
    let fps = table.opt_int("fps", 1, 1000)?;
    let representative_frame = table.opt_count("representative_frame")?.unwrap_or(0);
    if let Frames::Sheet {
        frames,
        columns,
        rows,
    } = frames
    {
        if rows * columns < frames || (rows - 1) * columns > frames {
            return Err(format!(
                "{frames} frames do not fit to {rows} rows of {columns}"
            ));
        }
        if frames == 1 && fps.is_some() {
            return Err("'fps' for only one frame".into());
        }
        if representative_frame >= frames {
            return Err("'representative_frame' is too high".into());
        }
    }
    let sound = match table.opt_table("sound_effect")? {
        Some(t) => Some(sound(t).within("sound_effect")?),
        None => None,
    };
    let one = Animation {
        name: name.into(),
        file: clean(&file).ok_or("bad path")?,
        hotspot: table.point("hotspot")?.ok_or("'hotspot' is missing")?,
        frame_time: fps.map_or(FRAME_TIME, |fps| 1000 / fps as u32),
        frames,
        representative_frame,
        play_once: table.opt_bool("play_once")?.unwrap_or(false),
        sound,
    };
    if !table.opt_bool("directional")?.unwrap_or(false) {
        return Ok(vec![one]);
    }
    let all = Direction::ALL.iter().map(|direction| Animation {
        name: format!("{name}_{}", direction.suffix()),
        file: format!("{}_{}", one.file, direction.suffix()),
        ..one.clone()
    });
    Ok(all.collect())
}

fn object(names: &Names, unit: &Unit) -> Res<Object> {
    let table = &unit.table;
    let mut attributes: Vec<AttributeId> = Vec::new();
    attributes.extend(unit.attributes.iter().filter_map(|a| names.attribute(a)));
    attributes.sort();
    attributes.dedup();
    let animations = animations(table)?;
    if !animations.is_empty() && !animations.iter().any(|a| a.name == "idle") {
        return Err("animation 'idle' is missing".into());
    }
    let icon = table.opt_str("icon")?;
    if icon.as_deref() == Some("") {
        return Err("'icon' is empty".into());
    }
    Ok(Object {
        name: unit.name.clone(),
        descname: table.str("descname")?,
        attributes,
        animations,
        icon,
    })
}

/// The six animations for a name.
fn directions(object: &Object, name: &str) -> Res<[AnimationId; 6]> {
    let mut out = [0; 6];
    for (id, direction) in out.iter_mut().zip(Direction::ALL) {
        *id = find_animation(object, &format!("{name}_{}", direction.suffix()))?;
    }
    Ok(out)
}

fn find_animation(object: &Object, name: &str) -> Res<AnimationId> {
    let found = object.animations.iter().position(|a| a.name == name);
    let found = found.ok_or_else(|| format!("animation '{name}' is missing"))?;
    Ok(found as AnimationId)
}

fn animation_names(object: &Object) -> Vec<String> {
    object.animations.iter().map(|a| a.name.clone()).collect()
}

/// A table `name = amount`.
fn amounts<T>(table: &Tree, find: impl Fn(&str) -> Option<T>) -> Res<Vec<(T, u32)>> {
    let mut out = Vec::new();
    for (name, amount) in table.named() {
        let id = find(name).ok_or_else(|| format!("unknown ware or worker '{name}'"))?;
        match whole(amount) {
            Some(n @ 1..=255) => out.push((id, n as u32)),
            _ => return Err(format!("the amount of '{name}' must be 1 to 255")),
        }
    }
    Ok(out)
}

fn wares(names: &Names, table: &Tree, field: &str) -> Res<Option<Wares>> {
    match table.opt_table(field)? {
        Some(t) => amounts(t, |name| names.ware(name)).within(field).map(Some),
        None => Ok(None),
    }
}

/// Programs in a table by name, in lower case.
fn programs<'a>(table: &'a Tree) -> Res<Vec<(String, &'a Tree)>> {
    let mut out: Vec<(String, &'a Tree)> = Vec::new();
    for (name, lines) in table.named_tables()? {
        let name = name.to_lowercase();
        if out.iter().any(|p| p.0 == name) {
            return Err(format!("program '{name}' exists twice"));
        }
        out.push((name, lines));
    }
    Ok(out)
}

fn worker(names: &Names, unit: &Unit, kind: WorkerKind) -> Res<Worker> {
    let table = &unit.table;
    let object = object(names, unit)?;
    if object.icon.is_none() {
        return Err("'icon' is missing".into());
    }
    let buildcost = match table.opt_table("buildcost")? {
        Some(t) => Some(amounts(t, |name| names.item(name)).within("buildcost")?),
        None => None,
    };
    let becomes = match (table.opt_str("becomes")?, table.opt_count("experience")?) {
        (Some(name), Some(experience)) => {
            let next = names.worker(&name);
            Some((
                next.ok_or_else(|| format!("unknown worker '{name}'"))?,
                experience,
            ))
        }
        (None, None) => None,
        _ => return Err("'becomes' and 'experience' belong together".into()),
    };
    let animations = animation_names(&object);
    let owner = Owner {
        names,
        name: &object.name,
        animations: &animations,
        inputs: &[],
        training: false,
        grows: false,
    };
    let mut parsed = Vec::new();
    if let Some(table) = table.opt_table("programs")? {
        for (name, lines) in programs(table)? {
            let lines = lines.strings()?;
            parsed.push(program::parse(
                &owner,
                &name,
                &lines,
                program::worker_action,
            )?);
        }
    }
    let walk = directions(&object, "walk")?;
    let loaded = match find_animation(&object, "walkload_e") {
        Ok(_) => directions(&object, "walkload")?,
        Err(_) => walk,
    };
    let soldier = match kind {
        WorkerKind::Soldier => Some(Box::new(soldier(table, &object)?)),
        _ => None,
    };
    Ok(Worker {
        kind,
        vision_range: table.count("vision_range")?,
        ware_hotspot: table.point("ware_hotspot")?.unwrap_or((0, 15)),
        buildcost,
        becomes,
        programs: parsed,
        walk,
        walk_loaded: loaded,
        soldier,
        object,
    })
}

fn soldier(table: &Tree, object: &Object) -> Res<Soldier> {
    let skill = |name: &str| {
        let t = table.table(name)?;
        let base = t.count("base").within(name)?;
        let maximum = t.opt_count("maximum").within(name)?.unwrap_or(base);
        if base > maximum {
            return Err(format!("{name}: 'base' is higher than 'maximum'"));
        }
        let max_level = t.int("max_level", 0, 255).within(name)? as u32;
        let pictures = t.table("pictures").within(name)?.strings().within(name)?;
        // The pictures may be missing, see `UnitHost::list`.
        let known = !pictures.iter().any(|p| p.contains('?'));
        if known && pictures.len() != max_level as usize + 1 {
            return Err(format!("{name}: one picture for each level is needed"));
        }
        Ok(SkillLevels {
            max_level,
            base,
            maximum,
            increase: t.count("increase_per_level").within(name)?,
            pictures,
        })
    };
    let by_level = |name: &str| {
        let mut out = Vec::new();
        for (animation, range) in table.table(name)?.named_tables().within(name)? {
            let id = find_animation(object, animation).within(name)?;
            out.push((id, levels(range).within(name)?));
        }
        Ok::<ByLevel, String>(out)
    };
    let both = |name: &str| {
        let west = by_level(&format!("{name}_w"))?;
        Ok::<[ByLevel; 2], String>([west, by_level(&format!("{name}_e"))?])
    };
    let mut walk = Vec::new();
    for entry in table.table("walk")?.tables().within("walk")? {
        let mut ids = [0; 6];
        for (id, direction) in ids.iter_mut().zip(Direction::ALL) {
            *id = find_animation(object, &entry.str(direction.suffix())?).within("walk")?;
        }
        walk.push((ids, levels(entry.table("range")?).within("walk")?));
    }
    Ok(Soldier {
        health: skill("health")?,
        attack: skill("attack")?,
        defense: skill("defense")?,
        evade: skill("evade")?,
        attack_success: both("attack_success")?,
        attack_failure: both("attack_failure")?,
        evade_success: both("evade_success")?,
        evade_failure: both("evade_failure")?,
        die: both("die")?,
        idle: by_level("idle")?,
        walk,
    })
}

fn levels(table: &Tree) -> Res<Levels> {
    let range = |skill: &str| {
        let from = table.int(&format!("min_{skill}"), 0, 255)? as u32;
        Ok::<(u32, u32), String>((from, table.int(&format!("max_{skill}"), 0, 255)? as u32))
    };
    Ok(Levels {
        health: range("health")?,
        attack: range("attack")?,
        defense: range("defense")?,
        evade: range("evade")?,
    })
}

fn building(names: &Names, unit: &Unit) -> Res<Building> {
    let table = &unit.table;
    let object = object(names, unit)?;
    let under_way = unit.kind == "constructionsite" || unit.kind == "dismantlesite";
    if object.icon.is_none() {
        return Err("'icon' is missing".into());
    }
    if object.animations.is_empty() {
        return Err("animation 'idle' is missing".into());
    }
    let size = match table.opt_str("size")?.as_deref() {
        Some("small") => Some(BuildingSize::Small),
        Some("medium") => Some(BuildingSize::Medium),
        Some("big") => Some(BuildingSize::Big),
        Some("mine") => Some(BuildingSize::Mine),
        Some("port") => Some(BuildingSize::Port),
        None if under_way => None,
        None => return Err("'size' is missing".into()),
        Some(other) => return Err(format!("unknown size '{other}'")),
    };
    let built_over = match table.opt_str("built_over_immovable")? {
        Some(name) => {
            let id = names.attribute(&name);
            Some(id.ok_or_else(|| format!("unknown attribute '{name}'"))?)
        }
        None => None,
    };
    let enhancement = match table.opt_table("enhancement")? {
        Some(t) => Some(enhancement(names, &unit.name, t).within("enhancement")?),
        None => None,
    };
    let buildcost = wares(names, table, "buildcost")?;
    let return_on_dismantle = wares(names, table, "return_on_dismantle")?;
    if buildcost.is_some() && return_on_dismantle.is_none() {
        return Err("'return_on_dismantle' is missing".into());
    }
    let mut checks = (false, false);
    if let Some(list) = table.opt_table("map_check")? {
        for check in list.strings().within("map_check")? {
            match check.as_str() {
                "seafaring" => checks.0 = true,
                "waterways" => checks.1 = true,
                _ => return Err(format!("unknown 'map_check': '{check}'")),
            }
        }
    }
    let kind = match &*unit.kind {
        "productionsite" => BuildingKind::ProductionSite(site(names, table, &object, false)?),
        "trainingsite" => {
            let messages = table.opt_table("messages")?;
            let message = |name| match messages {
                Some(t) => t.str(name).within("messages"),
                None => Ok(String::new()),
            };
            BuildingKind::TrainingSite(
                site(names, table, &object, true)?,
                TrainingSite {
                    soldier_capacity: table.count("soldier_capacity")?,
                    trainer_patience: table.count("trainer_patience")?,
                    no_soldier: message("no_soldier")?,
                    no_soldier_for_level: message("no_soldier_for_level")?,
                },
            )
        }
        "militarysite" => {
            let messages = table.table("messages")?;
            let message = |name| messages.str(name).within("messages");
            BuildingKind::MilitarySite(MilitarySite {
                max_soldiers: table.int("max_soldiers", 1, 10_000)? as u32,
                heal_per_second: table.count("heal_per_second")?,
                conquers: table.int("conquers", 1, 100)? as u32,
                prefer_heroes: table
                    .opt_bool("prefer_heroes")?
                    .ok_or("'prefer_heroes' is missing")?,
                messages: MilitaryMessages {
                    occupied: message("occupied")?,
                    aggressor: message("aggressor")?,
                    attack: message("attack")?,
                    defeated_enemy: message("defeated_enemy")?,
                    defeated_you: message("defeated_you")?,
                },
            })
        }
        "warehouse" => BuildingKind::Warehouse(Warehouse {
            heal_per_second: table.count("heal_per_second")?,
            conquers: table.opt_int("conquers", 0, 100)?.unwrap_or(0) as u32,
            max_garrison: table.opt_count("max_garrison")?.unwrap_or(0),
        }),
        "market" => {
            let carrier = |field| {
                let name = table.str(field)?;
                names
                    .worker(&name)
                    .ok_or_else(|| format!("unknown worker '{name}'"))
            };
            BuildingKind::Market {
                local_carrier: carrier("local_carrier")?,
                trade_carrier: carrier("trade_carrier")?,
            }
        }
        "constructionsite" => BuildingKind::ConstructionSite,
        _ => BuildingKind::DismantleSite,
    };
    Ok(Building {
        size,
        buildcost,
        return_on_dismantle,
        enhancement,
        enhanced_from: None,
        destructible: table.opt_bool("destructible")?.unwrap_or(true),
        built_over,
        needs_seafaring: checks.0,
        needs_waterways: checks.1,
        // 0 has the same meaning as nothing.
        vision_range: table.opt_count("vision_range")?.filter(|&r| r > 0),
        ai: ai_hints(table.table("aihints")?).within("aihints")?,
        kind,
        object,
    })
}

fn enhancement(names: &Names, own: &str, table: &Tree) -> Res<Enhancement> {
    let name = table.str("name")?;
    if name == own {
        return Err("to itself".into());
    }
    let cost = wares(names, table, "enhancement_cost")?;
    let back = wares(names, table, "enhancement_return_on_dismantle")?;
    Ok(Enhancement {
        building: names
            .building(&name)
            .ok_or_else(|| format!("unknown building '{name}'"))?,
        cost: cost.ok_or("'enhancement_cost' is missing")?,
        return_on_dismantle: back.ok_or("'enhancement_return_on_dismantle' is missing")?,
    })
}

fn ai_hints(table: &Tree) -> Res<AiHints> {
    let flag = |name| Ok::<bool, String>(table.opt_bool(name)?.unwrap_or(false));
    let count = |name, default| Ok::<u32, String>(table.opt_count(name)?.unwrap_or(default));
    let limit = |name| {
        let n = table.opt_int(name, -1, 10_000)?;
        Ok::<Option<u32>, String>(n.and_then(|n| u32::try_from(n).ok()))
    };
    Ok(AiHints {
        needs_water: flag("needs_water")?,
        space_consumer: flag("space_consumer")?,
        expansion: flag("expansion")?,
        fighting: flag("fighting")?,
        mountain_conqueror: flag("mountain_conqueror")?,
        shipyard: flag("shipyard")?,
        supports_seafaring: flag("supports_seafaring")?,
        requires_supporters: flag("requires_supporters")?,
        prohibited_till: count("prohibited_till", 0)?,
        forced_after: count("forced_after", 864_000)?,
        basic_amount: count("basic_amount", 0)?,
        limits: [
            limit("very_weak_ai_limit")?,
            limit("weak_ai_limit")?,
            limit("normal_ai_limit")?,
        ],
        trainingsites_max_percent: table
            .opt_int("trainingsites_max_percent", 0, 100)?
            .unwrap_or(0) as u32,
    })
}

fn site(names: &Names, table: &Tree, object: &Object, training: bool) -> Res<ProductionSite> {
    let mut inputs: Vec<(Item, u32)> = Vec::new();
    if let Some(list) = table.opt_table("inputs")? {
        for entry in list.tables().within("inputs")? {
            let name = entry.str("name").within("inputs")?;
            let item = names.item(&name);
            let item = item.ok_or_else(|| format!("inputs: unknown ware or worker '{name}'"))?;
            if inputs.iter().any(|i| i.0 == item) {
                return Err(format!("inputs: '{name}' exists twice"));
            }
            inputs.push((item, entry.int("amount", 1, 255).within("inputs")? as u32));
        }
    }
    let positions = table.table("working_positions")?;
    let working_positions = amounts(positions, |name| names.worker(name));
    let animations = animation_names(object);
    let owner = Owner {
        names,
        name: &object.name,
        animations: &animations,
        inputs: &inputs,
        training,
        grows: false,
    };
    let mut parsed = Vec::new();
    for (name, table) in programs(table.table("programs")?)? {
        parsed.push(site_program(&owner, name, table)?);
    }
    if !training
        && !parsed
            .iter()
            .any(|p: &SiteProgram| p.program.name == "main")
    {
        return Err("program 'main' is missing".into());
    }
    let out_of_resource = match table.opt_table("out_of_resource_notification")? {
        Some(t) => Some(OutOfResource {
            title: t.str("title")?,
            heading: t.str("heading")?,
            message: t.str("message")?,
            productivity_threshold: t.opt_count("productivity_threshold")?.unwrap_or(100),
        }),
        None => None,
    };
    let working_positions = working_positions.within("working_positions")?;
    if working_positions.is_empty() {
        return Err("no 'working_positions'".into());
    }
    drop(animations);
    Ok(ProductionSite {
        inputs,
        working_positions,
        programs: parsed,
        out_of_resource,
        resource_not_needed: table.opt_str("resource_not_needed_message")?,
    })
}

fn site_program(owner: &Owner, name: String, table: &Tree) -> Res<SiteProgram> {
    // The name that `main` had long ago.
    let name = match name.as_str() {
        "work" => "main".to_string(),
        _ => name,
    };
    let read = || {
        let lines = table.table("actions")?.strings()?;
        Ok::<_, String>((table.str("descname")?, lines))
    };
    let (descname, lines) = read().within(&format!("program '{name}'"))?;
    Ok(SiteProgram {
        descname,
        program: program::parse(owner, &name, &lines, program::site_action)?,
    })
}

fn immovable(names: &Names, unit: &Unit) -> Res<Immovable> {
    let table = &unit.table;
    let object = object(names, unit)?;
    if object.animations.is_empty() {
        return Err("animation 'idle' is missing".into());
    }
    let size = match table.opt_str("size")?.as_deref() {
        None | Some("none") => ImmovableSize::None,
        Some("small") => ImmovableSize::Small,
        Some("medium") => ImmovableSize::Medium,
        Some("big") => ImmovableSize::Big,
        Some(other) => return Err(format!("unknown size '{other}'")),
    };
    let terrain_affinity = match table.opt_table("terrain_affinity")? {
        Some(t) => Some(TerrainAffinity {
            fertility: t.int("preferred_fertility", 0, 1000)? as u32,
            humidity: t.int("preferred_humidity", 0, 1000)? as u32,
            temperature: t.int("preferred_temperature", 0, 100_000)? as u32,
            pickiness: t.int("pickiness", 0, 99)? as u32,
        }),
        None => None,
    };
    let has = |attribute: &str| unit.attributes.iter().any(|a| a == attribute);
    if has("resi") && object.icon.is_none() {
        return Err("'icon' is missing".into());
    }
    let species = table.opt_str("species")?;
    if has("tree") && species.is_none() {
        return Err("'species' is missing".into());
    }
    let animations = animation_names(&object);
    let owner = Owner {
        names,
        name: &object.name,
        animations: &animations,
        inputs: &[],
        training: false,
        grows: terrain_affinity.is_some(),
    };
    let mut parsed = Vec::new();
    for (name, lines) in programs(table.table("programs")?)? {
        let lines = lines.strings()?;
        parsed.push(program::parse(
            &owner,
            &name,
            &lines,
            program::immovable_action,
        )?);
    }
    if !parsed.iter().any(|p| p.name == "main") {
        let lines = ["animate=idle".to_string()];
        parsed.push(program::parse(
            &owner,
            "main",
            &lines,
            program::immovable_action,
        )?);
    }
    Ok(Immovable {
        size,
        buildcost: wares(names, table, "buildcost")?,
        terrain_affinity,
        species,
        programs: parsed,
        object,
    })
}

fn ship(names: &Names, unit: &Unit) -> Res<Ship> {
    let table = &unit.table;
    let object = object(names, unit)?;
    Ok(Ship {
        vision_range: table.count("vision_range")?,
        capacity: table.opt_count("capacity")?.unwrap_or(20),
        hitpoints: table.count("hitpoints")?,
        min_attack: table.count("min_attack")?,
        max_attack: table.count("max_attack")?,
        defense: table.count("defense")?,
        attack_accuracy: table.count("attack_accuracy")?,
        heal_per_second: table.count("heal_per_second")?,
        names: table.table("names")?.strings()?,
        sail: directions(&object, "sail")?,
        object,
    })
}

fn critter(names: &Names, unit: &Unit) -> Res<Critter> {
    let table = &unit.table;
    let object = object(names, unit)?;
    let mut herbivore = Vec::new();
    if let Some(list) = table.opt_table("herbivore")? {
        let list = list.strings().within("herbivore")?;
        // Food that nothing on any map has is no error.
        herbivore.extend(list.iter().filter_map(|name| names.attribute(name)));
    }
    let carnivore = table.opt_bool("carnivore")?.unwrap_or(false);
    let appetite = table.opt_int("appetite", 0, 100)?;
    if appetite.is_some() != (carnivore || table.has("herbivore")) {
        return Err("'appetite' belongs to 'carnivore' and 'herbivore'".into());
    }
    let owner = Owner {
        names,
        name: &object.name,
        animations: &[],
        inputs: &[],
        training: false,
        grows: false,
    };
    let mut parsed = Vec::new();
    for (name, lines) in programs(table.table("programs")?)? {
        let lines = lines.strings()?;
        parsed.push(program::parse(
            &owner,
            &name,
            &lines,
            program::critter_action,
        )?);
    }
    Ok(Critter {
        size: table.int("size", 1, 10)? as u32,
        carnivore,
        herbivore,
        appetite: appetite.unwrap_or(0) as u32,
        reproduction_rate: table.int("reproduction_rate", 1, 100)? as u32,
        programs: parsed,
        walk: directions(&object, "walk")?,
        object,
    })
}

fn terrain(names: &Names, table: &Tree, addon: u32) -> Res<Terrain> {
    let name = table.str("name")?;
    let kind = match &*table.str("is")? {
        "arable" => TerrainKind::Arable,
        "walkable" => TerrainKind::Walkable,
        "water" => TerrainKind::Water,
        "unreachable" => TerrainKind::Unreachable,
        "mineable" => TerrainKind::Mineable,
        "unwalkable" => TerrainKind::Unwalkable,
        other => return Err(format!("unknown kind '{other}'")),
    };
    let find = |name: &str| {
        let id = names.resource(name);
        id.ok_or_else(|| format!("unknown resource '{name}'"))
    };
    let mut valid_resources = Vec::new();
    for resource in table.table("valid_resources")?.strings()? {
        valid_resources.push(find(&resource)?);
    }
    let amount = table.count("default_resource_amount")?;
    let default_resource = match &*table.str("default_resource")? {
        "" if amount > 0 => return Err("'default_resource' is missing".into()),
        "" => None,
        name => Some((find(name)?, amount)),
    };
    if let Some((id, 1..)) = default_resource
        && !valid_resources.contains(&id)
    {
        return Err("'default_resource' is not one of the valid ones".into());
    }
    let mut enhancement = Vec::new();
    if let Some(list) = table.opt_table("enhancement")? {
        for (category, target) in list.named() {
            enhancement.push(terraform(names, &name, category, target)?);
        }
    }
    let (textures, frame_time) = textures(table)?;
    Ok(Terrain {
        descname: table.str("descname")?,
        kind,
        valid_resources,
        default_resource,
        // Layers of add-ons come above the same ones of the original.
        dither_layer: table.int("dither_layer", 0, 1_000_000)? as u32 * 100 + addon,
        temperature: table.int("temperature", 0, 100_000)? as u32,
        fertility: table.int("fertility", 1, 999)? as u32,
        humidity: table.int("humidity", 1, 999)? as u32,
        enhancement,
        textures,
        frame_time,
        name,
    })
}

fn terraform(names: &Names, own: &str, category: &str, target: &Node) -> Res<(String, TerrainId)> {
    let Node::Str(target) = target else {
        return Err("enhancement: a name is needed".into());
    };
    if &**target == own {
        return Err("enhancement: to itself".into());
    }
    let id = names.terrain(target);
    let id = id.ok_or_else(|| format!("enhancement: unknown terrain '{target}'"))?;
    Ok((category.into(), id))
}

fn textures(table: &Tree) -> Res<(Vec<String>, u32)> {
    let textures = table.table("textures")?.strings().within("textures")?;
    let fps = table.opt_int("fps", 1, 1000)?;
    if textures.is_empty() {
        return Err("no 'textures'".into());
    }
    if textures.len() == 1 && !textures[0].contains('?') && fps.is_some() {
        return Err("'fps' for only one picture".into());
    }
    Ok((textures, fps.map_or(FRAME_TIME, |fps| 1000 / fps as u32)))
}

fn resource(table: &Tree) -> Res<Resource> {
    let mut editor_pictures = Vec::new();
    for (limit, picture) in table.table("editor_pictures")?.numbered() {
        match (u32::try_from(limit), picture) {
            (Ok(limit), Node::Str(picture)) => editor_pictures.push((limit, picture.to_string())),
            _ => return Err("'editor_pictures' needs names of files by amount".into()),
        }
    }
    if editor_pictures.is_empty() {
        return Err("no 'editor_pictures'".into());
    }
    Ok(Resource {
        name: table.str("name")?,
        descname: table.str("descname")?,
        detectable: table
            .opt_bool("detectable")?
            .ok_or("'detectable' is missing")?,
        timeout_ms: table.count("timeout_ms")?,
        timeout_radius: table.count("timeout_radius")?,
        max_amount: table.int("max_amount", 0, 255)? as u32,
        representative_image: table.str("representative_image")?,
        editor_pictures,
    })
}

/// `helptexts = { purpose = "…", note = { "…", "…" } }`
fn help(table: &Tree) -> Res<HelpTexts> {
    let mut out = Vec::new();
    let Some(topics) = table.opt_table("helptexts")? else {
        return Ok(out);
    };
    for (topic, text) in topics.named() {
        let text = match text {
            Node::Str(s) => s.to_string(),
            Node::Table(t) => t.strings().within("helptexts")?.join(" "),
            other => {
                return Err(format!(
                    "helptexts.{topic} must be a text, not {}",
                    other.kind()
                ));
            }
        };
        if !text.is_empty() {
            out.push((topic.to_string(), text));
        }
    }
    Ok(out)
}

/// The columns of `wares_order` and `workers_order`.
fn columns<T>(table: &Tree, read: impl Fn(&Tree) -> Res<T>) -> Res<Vec<Vec<T>>> {
    let mut out = Vec::new();
    for (_, column) in table.numbered() {
        let Node::Table(column) = column else {
            return Err("a column must be a table".into());
        };
        let entries: Res<Vec<T>> = column.tables()?.into_iter().map(&read).collect();
        out.push(entries?);
    }
    Ok(out)
}

fn tribe(
    names: &Names,
    unit: &Unit,
    info: &Tree,
    addon: Option<String>,
    loader: &mut Loader,
) -> Res<Tribe> {
    let table = &unit.table;
    let wares = columns(table.table("wares_order")?, |entry| {
        let name = entry.str("name")?;
        Ok(TribeWare {
            ware: names
                .ware(&name)
                .ok_or_else(|| format!("unknown ware '{name}'"))?,
            target_quantity: entry.opt_count("default_target_quantity").within(&name)?,
            preciousness: entry.count("preciousness").within(&name)?,
            help: help(entry).within(&name)?,
        })
    });
    let wares = wares.within("wares_order")?;
    let find_worker = |name: &str| {
        let id = names.worker(name);
        id.ok_or_else(|| format!("unknown worker '{name}'"))
    };
    let workers = columns(table.table("workers_order")?, |entry| {
        let name = entry.str("name")?;
        let target_quantity = entry.opt_count("default_target_quantity").within(&name)?;
        let preciousness = entry.opt_count("preciousness").within(&name)?;
        if target_quantity.is_some() && preciousness.is_none() {
            return Err(format!("{name}: 'preciousness' is missing"));
        }
        Ok(TribeWorker {
            worker: find_worker(&name)?,
            target_quantity,
            preciousness,
            help: help(entry).within(&name)?,
        })
    });
    let workers = workers.within("workers_order")?;
    let find_building = |name: &str| {
        let id = names.building(name);
        id.ok_or_else(|| format!("unknown building '{name}'"))
    };
    let find_immovable = |name: &str| {
        let id = names.immovable(name);
        id.ok_or_else(|| format!("unknown immovable '{name}'"))
    };
    let mut buildings = Vec::new();
    for entry in table.table("buildings")?.tables()? {
        let name = entry.str("name")?;
        buildings.push((find_building(&name)?, help(entry).within(&name)?));
    }
    let mut immovables = Vec::new();
    for entry in table.table("immovables")?.tables()? {
        let name = entry.str("name")?;
        immovables.push((find_immovable(&name)?, help(entry).within(&name)?));
    }
    let mut resource_indicators = Vec::new();
    for (name, list) in table.table("resource_indicators")?.named_tables()? {
        let resource = match name {
            "" => None,
            _ => {
                let id = names.resource(name);
                Some(id.ok_or_else(|| format!("unknown resource '{name}'"))?)
            }
        };
        let mut signs = Vec::new();
        for (limit, sign) in list.numbered() {
            match (u32::try_from(limit), sign) {
                (Ok(limit), Node::Str(sign)) => signs.push((limit, find_immovable(sign)?)),
                _ => return Err("'resource_indicators' needs names by amount".into()),
            }
        }
        if signs.is_empty() {
            return Err(format!("no 'resource_indicators' for '{name}'"));
        }
        resource_indicators.push((resource, signs));
    }
    let mut collectors_points = Vec::new();
    for entry in table.table("collectors_points_table")?.tables()? {
        let name = entry.str("ware")?;
        let id = names
            .ware(&name)
            .ok_or_else(|| format!("unknown ware '{name}'"))?;
        collectors_points.push((id, entry.count("points")?));
    }
    let mut carriers = Vec::new();
    if let Some(list) = table.opt_table("carriers")? {
        for name in list.strings()? {
            carriers.push(find_worker(&name)?);
        }
    } else {
        for field in ["carrier", "carrier2"] {
            if let Some(name) = table.opt_str(field)? {
                carriers.push(find_worker(&name)?);
            }
        }
    }
    if carriers.is_empty() {
        return Err("no 'carriers'".into());
    }
    let animations = animations(table)?;
    for needed in ["flag", "frontier", "pinned_note"] {
        if !animations.iter().any(|a| a.name == needed) {
            return Err(format!("animation '{needed}' is missing"));
        }
    }
    let roads = table.table("roads")?;
    let road = |kind| roads.table(kind)?.strings().within("roads");
    let mut fastplace = Vec::new();
    if let Some(list) = table.opt_table("fastplace")? {
        for (key, name) in list.named() {
            let Node::Str(name) = name else {
                return Err("'fastplace' needs names of buildings".into());
            };
            match names.building(name) {
                Some(id) if buildings.iter().any(|b| b.0 == id) => fastplace.push((key.into(), id)),
                _ => {
                    let what = format!("{}: fastplace.{key}: no building '{name}'", unit.name);
                    loader.warnings.push(what);
                }
            }
        }
    }
    let mut toolbar = Vec::new();
    if let Some(list) = table.opt_table("toolbar")? {
        for (key, picture) in list.named() {
            let Node::Str(picture) = picture else {
                return Err("'toolbar' needs names of files".into());
            };
            toolbar.push((key.to_string(), picture.to_string()));
        }
    }
    let warehouse_names = match table.opt_table("warehouse_names")? {
        Some(list) => list.strings()?,
        None => Vec::new(),
    };
    let text = |name: &str, default: &str| {
        let text = table.opt_str(name)?;
        Ok::<String, String>(text.unwrap_or_else(|| default.into()))
    };
    let special = |name: &str| find_worker(&table.str(name)?);
    let ship = table.str("ship")?;
    Ok(Tribe {
        name: unit.name.clone(),
        descname: info.str("descname")?,
        author: info.str("author")?,
        tooltip: info.str("tooltip")?,
        icon: info.str("icon")?,
        // The field may only repeat what is known from the folder.
        addon: info.opt_str("addon")?.or(addon),
        suited_for_ai: info.opt_bool("suited_for_ai")?.unwrap_or(true),
        // Read when everything else is known.
        starting_conditions: Vec::new(),
        wares,
        workers,
        buildings,
        immovables,
        resource_indicators,
        collectors_points,
        carriers,
        builder: special("builder")?,
        geologist: special("geologist")?,
        soldier: special("soldier")?,
        ferry: special("ferry")?,
        ship: names
            .ship(&ship)
            .ok_or_else(|| format!("unknown ship '{ship}'"))?,
        port: find_building(&table.str("port")?)?,
        scouts_house: find_building(&table.str("scouts_house")?)?,
        animations,
        bridge_height: table.count("bridge_height")?,
        roads: Roads {
            normal: road("normal")?,
            busy: road("busy")?,
            waterway: road("waterway")?,
        },
        warehouse_names,
        texts: TribeTexts {
            worker_missing: text("productionsite_worker_missing", "Worker missing")?,
            workers_missing: text("productionsite_workers_missing", "Workers missing")?,
            worker_coming: text("productionsite_worker_coming", "Worker is coming")?,
            workers_coming: text("productionsite_workers_coming", "Workers are coming")?,
            experienced_worker_missing: text(
                "productionsite_experienced_worker_missing",
                "Expert missing",
            )?,
            experienced_workers_missing: text(
                "productionsite_experienced_workers_missing",
                "Experts missing",
            )?,
            soldier_context: text("soldier_context", "empire_soldier")?,
            soldiers: [
                [
                    text("soldier_0_sg", "%1% soldier (+%2%)")?,
                    text("soldier_0_pl", "%1% soldiers (+%2%)")?,
                ],
                [
                    text("soldier_1_sg", "%1% soldier")?,
                    text("soldier_1_pl", "%1% soldiers")?,
                ],
                [
                    text("soldier_2_sg", "%1%(+%2%) soldier (+%3%)")?,
                    text("soldier_2_pl", "%1%(+%2%) soldiers (+%3%)")?,
                ],
                [
                    text("soldier_3_sg", "%1%(+%2%) soldier")?,
                    text("soldier_3_pl", "%1%(+%2%) soldiers")?,
                ],
            ],
        },
        toolbar,
        fastplace,
    })
}

fn editor(names: &Names, table: &Tree) -> Res<Editor> {
    let mut categories = Vec::new();
    for kind in ["critters", "immovables", "terrains"] {
        for entry in table.table(kind)?.tables()? {
            let items = entry.table("items")?.strings()?;
            let items = match kind {
                "critters" => all(&items, |n| names.critter(n)).map(EditorItems::Critters),
                "immovables" => all(&items, |n| names.immovable(n)).map(EditorItems::Immovables),
                _ => all(&items, |n| names.terrain(n)).map(EditorItems::Terrains),
            };
            categories.push(EditorCategory {
                name: entry.str("name")?,
                descname: entry.str("descname")?,
                picture: entry.str("picture")?,
                items_per_row: entry.count("items_per_row")?,
                items: items?,
            });
        }
    }
    Ok(Editor {
        categories,
        resources: all(&table.table("resources")?.strings()?, |n| names.resource(n))?,
    })
}

fn all<T>(items: &[String], find: impl Fn(&str) -> Option<T>) -> Res<Vec<T>> {
    let find = |name: &String| find(name).ok_or_else(|| format!("unknown unit '{name}'"));
    items.iter().map(find).collect()
}

/// Relations that need all units: who is enhanced from whom, and whether
/// called programs exist.
fn link(data: &mut Data, errors: &mut Vec<String>) {
    for i in 0..data.buildings.len() {
        if let Some(enhancement) = &data.buildings[i].enhancement {
            let target = enhancement.building.index();
            data.buildings[target]
                .enhanced_from
                .get_or_insert(BuildingId(i as u16));
        }
    }
    for worker in &data.workers {
        for program in &worker.programs {
            for action in &program.actions {
                if let WorkerAction::RepeatSearch {
                    program: called, ..
                } = action
                    && worker.program(called).is_none()
                {
                    errors.push(format!("{}: no program '{called}'", worker.object.name));
                }
            }
        }
        if let Some((next, _)) = worker.becomes
            && data.workers[next.index()].kind != worker.kind
        {
            errors.push(format!(
                "{}: becomes another kind of worker",
                worker.object.name
            ));
        }
    }
    for building in &data.buildings {
        let Some(site) = building.site() else {
            continue;
        };
        let main = &data.workers[site.working_positions[0].0.index()];
        for SiteProgram { program, .. } in &site.programs {
            let mut checked = None;
            for action in &program.actions {
                let problem = match action {
                    SiteAction::Call {
                        program: called, ..
                    } if *called == program.name => Some("calls itself".to_string()),
                    SiteAction::Call {
                        program: called, ..
                    } => {
                        let missing = site.program(called).is_none();
                        missing.then(|| format!("no program '{called}'"))
                    }
                    SiteAction::CallWorker {
                        program: called, ..
                    }
                    | SiteAction::Construct {
                        program: called, ..
                    } => {
                        let missing = main.program(called).is_none();
                        missing.then(|| format!("{} has no program '{called}'", main.object.name))
                    }
                    SiteAction::CheckSoldier { skill, level } => {
                        checked = Some((*skill, *level));
                        None
                    }
                    SiteAction::Train { skill, level } => match checked {
                        Some((from, low)) if from == *skill && low < *level => None,
                        _ => Some("'train' does not fit to 'checksoldier'".into()),
                    },
                    _ => None,
                };
                if let Some(problem) = problem {
                    let place = format!("{}, program '{}'", building.object.name, program.name);
                    errors.push(format!("{place}: {problem}"));
                }
            }
        }
    }
    for immovable in &data.immovables {
        let waits = immovable.programs.iter().flat_map(|p| &p.actions);
        let mut waits = waits.filter(|a| matches!(a, ImmovableAction::Construct { .. }));
        if waits.next().is_some() && immovable.buildcost.is_none() {
            errors.push(format!(
                "{}: 'construct' without 'buildcost'",
                immovable.object.name
            ));
        }
    }
}

/// The arguments of `modify_unit` after type, name and property.
struct Args<'a>(&'a [Node]);

impl Args<'_> {
    fn text(&self, i: usize) -> Res<String> {
        match self.0.get(i) {
            Some(Node::Str(s)) => Ok(s.to_string()),
            _ => Err(format!("argument {} must be a string", i + 4)),
        }
    }

    fn count(&self, i: usize) -> Res<u32> {
        let n = self
            .0
            .get(i)
            .and_then(whole)
            .and_then(|n| u32::try_from(n).ok());
        n.ok_or_else(|| format!("argument {} must be a number", i + 4))
    }

    /// Nil arrives as `false`.
    fn opt_count(&self, i: usize) -> Res<Option<u32>> {
        match self.0.get(i) {
            None | Some(Node::Bool(false)) => Ok(None),
            _ => self.count(i).map(Some),
        }
    }

    fn table(&self, i: usize) -> Res<&Tree> {
        match self.0.get(i) {
            Some(Node::Table(t)) => Ok(t),
            _ => Err(format!("argument {} must be a table", i + 4)),
        }
    }
}

/// `"set", name, amount` or `"remove", name`.
fn change_amounts<T: PartialEq + Ord + Copy>(
    list: &mut Vec<(T, u32)>,
    args: &Args,
    find: impl Fn(&str) -> Option<T>,
) -> Res<()> {
    let name = args.text(1)?;
    let id = find(&name).ok_or_else(|| format!("unknown ware or worker '{name}'"))?;
    list.retain(|entry| entry.0 != id);
    match &*args.text(0)? {
        "remove" => {}
        "set" => {
            list.push((id, args.count(2)?));
            // Ids are in the order of the names, like the original lists.
            list.sort();
        }
        other => return Err(format!("unknown command '{other}'")),
    }
    Ok(())
}

fn modify(data: &mut Data, names: &Names, change: &Change) -> Res<()> {
    let [
        Node::Str(kind),
        Node::Str(name),
        Node::Str(property),
        rest @ ..,
    ] = &change.values[..]
    else {
        return Err("modify_unit needs a type, a name and a property".into());
    };
    let args = Args(rest);
    let place = format!("modify_unit '{name}', '{property}'");
    let missing = || format!("unknown {kind}");
    let unknown = || Err("unknown property".to_string());
    let result = match &**kind {
        "resource" => {
            let id = names.resource(name).ok_or_else(missing).within(&place)?;
            let resource = &mut data.resources[id.index()];
            match &**property {
                "max_amount" => args.count(0).map(|n| resource.max_amount = n),
                "descname" => args.text(0).map(|t| resource.descname = t),
                _ => unknown(),
            }
        }
        "terrain" => {
            let id = names.terrain(name).ok_or_else(missing).within(&place)?;
            let terrain = &mut data.terrains[id.index()];
            match &**property {
                "enhancement" => (|| {
                    let category = args.text(0)?;
                    let target = Node::Str(args.text(1)?.into());
                    let new = terraform(names, name, &category, &target)?;
                    terrain.enhancement.retain(|e| e.0 != category);
                    terrain.enhancement.push(new);
                    terrain.enhancement.sort();
                    Ok(())
                })(),
                "textures" => args.table(0).and_then(textures).map(|(files, time)| {
                    terrain.textures = files;
                    terrain.frame_time = time;
                }),
                "descname" => args.text(0).map(|t| terrain.descname = t),
                _ => unknown(),
            }
        }
        "critter" | "immovable" | "ship" => {
            let object = match &**kind {
                "critter" => names
                    .critter(name)
                    .map(|id| &mut data.critters[id.index()].object),
                "ship" => names
                    .ship(name)
                    .map(|id| &mut data.ships[id.index()].object),
                _ => names
                    .immovable(name)
                    .map(|id| &mut data.immovables[id.index()].object),
            };
            let object = object.ok_or_else(missing).within(&place)?;
            match &**property {
                "descname" => args.text(0).map(|t| object.descname = t),
                _ => unknown(),
            }
        }
        "ware" => {
            let id = names.ware(name).ok_or_else(missing).within(&place)?;
            match &**property {
                "descname" => args
                    .text(0)
                    .map(|t| data.wares[id.index()].object.descname = t),
                "target_quantity" | "preciousness" => (|| {
                    let ware = of_tribe(&mut data.tribes, &args.text(0)?, |t| &mut t.wares)?;
                    let ware = { ware }
                        .find(|w| w.ware == id)
                        .ok_or("the tribe has no such ware")?;
                    match &**property {
                        "preciousness" => ware.preciousness = args.count(1)?,
                        _ => ware.target_quantity = args.opt_count(1)?,
                    }
                    Ok(())
                })(),
                _ => unknown(),
            }
        }
        "worker" => {
            let id = names.worker(name).ok_or_else(missing).within(&place)?;
            match &**property {
                // For all tribes that have this worker.
                "target_quantity" => args.opt_count(0).map(|n| {
                    let workers = data
                        .tribes
                        .iter_mut()
                        .flat_map(|t| &mut t.workers)
                        .flatten();
                    workers
                        .filter(|w| w.worker == id)
                        .for_each(|w| w.target_quantity = n);
                }),
                "preciousness" => (|| {
                    let found = of_tribe(&mut data.tribes, &args.text(0)?, |t| &mut t.workers)?;
                    let found = { found }.find(|w| w.worker == id);
                    found.ok_or("the tribe has no such worker")?.preciousness =
                        Some(args.count(1)?);
                    Ok(())
                })(),
                _ => modify_worker(&mut data.workers[id.index()], names, property, &args),
            }
        }
        "tribe" => {
            let tribe = data.tribes.iter_mut().find(|t| t.name == **name);
            let tribe = tribe.ok_or_else(missing).within(&place)?;
            modify_tribe(tribe, names, property, &args)
        }
        "building" | "productionsite" | "trainingsite" | "militarysite" | "warehouse" => {
            let id = names.building(name).ok_or_else(missing).within(&place)?;
            modify_building(
                &mut data.buildings[id.index()],
                names,
                kind,
                property,
                &args,
            )
        }
        _ => Err(format!("unknown type '{kind}'")),
    };
    result.within(&place)
}

/// The wares or workers of a tribe.
fn of_tribe<'a, T: 'a>(
    tribes: &'a mut [Tribe],
    name: &str,
    list: fn(&mut Tribe) -> &mut Vec<Vec<T>>,
) -> Res<impl Iterator<Item = &'a mut T> + use<'a, T>> {
    let tribe = tribes.iter_mut().find(|t| t.name == name);
    let tribe = tribe.ok_or_else(|| format!("unknown tribe '{name}'"))?;
    Ok(list(tribe).iter_mut().flatten())
}

/// The last argument of the `add_…` properties is a table with the help
/// texts.
fn modify_tribe(tribe: &mut Tribe, names: &Names, property: &str, args: &Args) -> Res<()> {
    let name = args.text(0)?;
    let missing = || format!("unknown unit '{name}'");
    // Columns count from 0.
    let column = |count: usize| match args.count(1)? as usize {
        n if n < count => Ok(n),
        _ => Err("no such column".to_string()),
    };
    match property {
        "descname" => tribe.descname = name,
        "add_ware" => {
            let ware = names.ware(&name).ok_or_else(missing)?;
            let column = column(tribe.wares.len())?;
            tribe.wares[column].push(TribeWare {
                ware,
                target_quantity: args.opt_count(2)?,
                preciousness: args.count(3)?,
                help: help(args.table(4)?)?,
            });
        }
        "add_worker" => {
            let worker = names.worker(&name).ok_or_else(missing)?;
            let column = column(tribe.workers.len())?;
            tribe.workers[column].push(TribeWorker {
                worker,
                target_quantity: args.opt_count(2)?,
                preciousness: args.opt_count(3)?,
                help: help(args.table(4)?)?,
            });
        }
        "add_building" => {
            let building = names.building(&name).ok_or_else(missing)?;
            tribe.buildings.push((building, help(args.table(1)?)?));
        }
        "add_immovable" => {
            let immovable = names.immovable(&name).ok_or_else(missing)?;
            tribe.immovables.push((immovable, help(args.table(1)?)?));
        }
        _ => return Err("unknown property".into()),
    }
    Ok(())
}

fn modify_worker(worker: &mut Worker, names: &Names, property: &str, args: &Args) -> Res<()> {
    match property {
        "descname" => worker.object.descname = args.text(0)?,
        "experience" => match &mut worker.becomes {
            Some((_, experience)) => *experience = args.count(0)?,
            None => return Err("this worker has no next rank".into()),
        },
        "becomes" => {
            let name = args.text(0)?;
            let next = names
                .worker(&name)
                .ok_or_else(|| format!("unknown worker '{name}'"))?;
            let experience = worker.becomes.map_or(0, |b| b.1);
            worker.becomes = Some((next, experience));
        }
        "programs" => {
            if args.text(0)? != "set" {
                return Err("only 'set' is possible".into());
            }
            let animations = animation_names(&worker.object);
            let owner = Owner {
                names,
                name: &worker.object.name,
                animations: &animations,
                inputs: &[],
                training: false,
                grows: false,
            };
            let name = args.text(1)?.to_lowercase();
            let lines = args.table(2)?.strings()?;
            let new = program::parse(&owner, &name, &lines, program::worker_action)?;
            worker.programs.retain(|p| p.name != name);
            worker.programs.push(new);
            worker.programs.sort_by(|a, b| a.name.cmp(&b.name));
        }
        "buildcost" => {
            let cost = worker.buildcost.get_or_insert_default();
            change_amounts(cost, args, |name| names.item(name))?;
        }
        _ => return Err("unknown property".into()),
    }
    Ok(())
}

fn modify_building(
    building: &mut Building,
    names: &Names,
    kind: &str,
    property: &str,
    args: &Args,
) -> Res<()> {
    let find = |name: &str| names.ware(name);
    match (kind, property) {
        ("building", "descname") => building.object.descname = args.text(0)?,
        ("building", "vision_range") => {
            building.vision_range = Some(args.count(0)?).filter(|&r| r > 0);
        }
        ("building" | "productionsite", "enhancement") => {
            let name = building.object.name.clone();
            building.enhancement = Some(enhancement(names, &name, args.table(0)?)?);
        }
        ("building", "buildcost") => {
            change_amounts(building.buildcost.get_or_insert_default(), args, find)?;
        }
        ("building", "return_on_dismantle") => {
            change_amounts(
                building.return_on_dismantle.get_or_insert_default(),
                args,
                find,
            )?;
        }
        // The costs lie with the building that is enhanced, but the original
        // changes those of the result.
        ("building", "enhancement_cost" | "enhancement_return_on_dismantle") => {
            let Some(enhancement) = &mut building.enhancement else {
                return Err("this building has no enhancement".into());
            };
            let list = match property {
                "enhancement_cost" => &mut enhancement.cost,
                _ => &mut enhancement.return_on_dismantle,
            };
            change_amounts(list, args, find)?;
        }
        _ => return modify_site(building, names, kind, property, args),
    }
    Ok(())
}

fn modify_site(
    building: &mut Building,
    names: &Names,
    kind: &str,
    property: &str,
    args: &Args,
) -> Res<()> {
    let animations = animation_names(&building.object);
    let own_name = building.object.name.clone();
    match (&mut building.kind, kind, property) {
        (BuildingKind::TrainingSite(_, training), "trainingsite", "soldier_capacity") => {
            training.soldier_capacity = args.count(0)?;
        }
        (BuildingKind::TrainingSite(_, training), "trainingsite", "trainer_patience") => {
            training.trainer_patience = args.count(0)?;
        }
        (BuildingKind::MilitarySite(site), "militarysite", "conquers") => {
            site.conquers = args.count(0)?;
        }
        (BuildingKind::MilitarySite(site), "militarysite", "heal_per_second") => {
            site.heal_per_second = args.count(0)?;
        }
        (BuildingKind::MilitarySite(site), "militarysite", "max_soldiers") => {
            site.max_soldiers = args.count(0)?;
        }
        (BuildingKind::Warehouse(house), "warehouse", "conquers") => {
            house.conquers = args.count(0)?;
        }
        (BuildingKind::Warehouse(house), "warehouse", "heal_per_second") => {
            house.heal_per_second = args.count(0)?;
        }
        (BuildingKind::Warehouse(house), "warehouse", "max_garrison") => {
            house.max_garrison = args.count(0)?;
        }
        (
            BuildingKind::ProductionSite(site) | BuildingKind::TrainingSite(site, _),
            "productionsite",
            "input",
        ) => {
            let (command, name) = (args.text(0)?, args.text(1)?);
            let item = match command.ends_with("_ware") {
                true => names.ware(&name).map(Item::Ware),
                false => names.worker(&name).map(Item::Worker),
            };
            let item = item.ok_or_else(|| format!("unknown ware or worker '{name}'"))?;
            let at = site.inputs.iter().position(|i| i.0 == item);
            match (&*command, at) {
                ("add_ware" | "add_worker", None) => site.inputs.push((item, args.count(2)?)),
                ("modify_ware" | "modify_worker", Some(at)) => site.inputs[at].1 = args.count(2)?,
                ("remove_ware" | "remove_worker", Some(at)) => drop(site.inputs.remove(at)),
                _ => return Err(format!("'{command}' is not possible for '{name}'")),
            }
        }
        (building_kind, "productionsite", "programs") => {
            let training = matches!(building_kind, BuildingKind::TrainingSite(..));
            let (BuildingKind::ProductionSite(site) | BuildingKind::TrainingSite(site, _)) =
                building_kind
            else {
                return Err("this building has no programs".into());
            };
            if args.text(0)? != "set" {
                return Err("only 'set' is possible".into());
            }
            let owner = Owner {
                names,
                name: &own_name,
                animations: &animations,
                inputs: &site.inputs,
                training,
                grows: false,
            };
            let name = args.text(1)?.to_lowercase();
            let new = site_program(&owner, name, args.table(2)?)?;
            site.programs.retain(|p| p.program.name != new.program.name);
            site.programs.push(new);
            site.programs
                .sort_by(|a, b| a.program.name.cmp(&b.program.name));
        }
        _ => return Err("unknown property for this type".into()),
    }
    Ok(())
}
