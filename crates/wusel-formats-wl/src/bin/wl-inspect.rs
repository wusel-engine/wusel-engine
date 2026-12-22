// SPDX-License-Identifier: GPL-3.0-or-later

//! Shows what the reader finds in Widelands' data files.

use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use wusel_formats_wl::addon::{self, Addon};
use wusel_formats_wl::map::Map;
use wusel_formats_wl::model::*;
use wusel_formats_wl::program::Program;
use wusel_formats_wl::sheet::{Picture, Scale, sprites};
use wusel_formats_wl::text::named;
use wusel_formats_wl::{Data, Files, Options, load};

const HELP: &str = "\
usage: wl-inspect [--data <folder>] [--addon <folder or zip>]... <command>

The data folder is Widelands' `data`; without --data it is $WUSEL_DATA_WL.

  tribes                          all tribes
  tribe <tribe>                   its buildings, workers and starting conditions
  show <unit>                     a ware, worker, building, immovable, ship,
                                  animal, terrain or resource with its programs
  find <part of a name>           names of units
  map <file or folder .wmf>       what is on a map
  picture <unit> <animation> <out.png>
                                  all frames in a row, for a red player";

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Res<()> {
    let mut folder = std::env::var_os("WUSEL_DATA_WL").map(PathBuf::from);
    let mut files = Files::new();
    let mut paths = Vec::new();
    let mut words = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match &*arg {
            "--data" => folder = Some(args.next().ok_or(HELP)?.into()),
            "--addon" => paths.push(PathBuf::from(args.next().ok_or(HELP)?)),
            _ => words.push(arg),
        }
    }
    let words: Vec<&str> = words.iter().map(|w| &**w).collect();
    if matches!(*words, [] | ["help" | "--help" | "-h"]) {
        println!("{HELP}");
        return Ok(());
    }
    files.mount(
        "",
        &folder.ok_or("no data folder: use --data or $WUSEL_DATA_WL")?,
    )?;
    let mut addons = Vec::new();
    for path in &paths {
        addons.push(Addon::mount(&mut files, path)?);
    }
    let addons = addon::load_order(&addons);
    let addons = addons.map_err(|names| format!("missing add-ons: {}", names.join(", ")))?;
    let data = load(&files, &addons, &Options::default())?;
    for warning in &data.warnings {
        eprintln!("warning: {warning}");
    }
    match *words {
        ["tribes"] => tribes(&data),
        ["tribe", name] => tribe(&data, data.tribe(name).ok_or("no such tribe")?),
        ["show", name] => return show(&data, name),
        ["find", part] => {
            for name in names(&data).into_iter().filter(|n| n.contains(part)) {
                println!("{name}");
            }
        }
        ["map", path] => return map(&data, Path::new(path)),
        ["picture", unit, animation, out] => {
            return picture(&data, &files, unit, animation, Path::new(out));
        }
        _ => return Err(HELP.into()),
    }
    Ok(())
}

fn tribes(data: &Data) {
    for tribe in &data.tribes {
        println!(
            "{:<12} {:<12} {:3} wares, {:2} workers, {:2} buildings, {} starting conditions",
            tribe.name,
            tribe.descname,
            tribe.wares.iter().flatten().count(),
            tribe.workers.iter().flatten().count(),
            tribe.buildings.len(),
            tribe.starting_conditions.len(),
        );
    }
    println!(
        "all: {} wares, {} workers, {} buildings, {} immovables, {} ships, {} critters, \
         {} terrains, {} resources; fingerprint {:016x}",
        data.wares.len(),
        data.workers.len(),
        data.buildings.len(),
        data.immovables.len(),
        data.ships.len(),
        data.critters.len(),
        data.terrains.len(),
        data.resources.len(),
        data.fingerprint,
    );
}

fn tribe(data: &Data, tribe: &Tribe) {
    println!("{} ({}): {}", tribe.descname, tribe.name, tribe.tooltip);
    println!("\nbuildings");
    for (id, _) in &tribe.buildings {
        let building = &data.buildings[id.index()];
        let size = building
            .size
            .map_or("-".into(), |s| format!("{s:?}").to_lowercase());
        let name = &building.object.name;
        println!("  {name:<40} {:<15} {size}", building.kind.type_name());
    }
    println!("\nworkers");
    for entry in tribe.workers.iter().flatten() {
        println!("  {}", data.workers[entry.worker.index()].object.name);
    }
    println!("\nwares");
    for entry in tribe.wares.iter().flatten() {
        println!("  {}", data.wares[entry.ware.index()].object.name);
    }
    for condition in &tribe.starting_conditions {
        println!("\n{}: {}", condition.descname, condition.tooltip);
        for step in &condition.steps {
            println!("  {}", named(data, &[], step));
        }
    }
}

fn programs<A: Debug>(data: &Data, object: &Object, programs: &[Program<A>]) {
    for program in programs {
        println!("\nprogram {}", program.name);
        for action in &program.actions {
            println!("  {}", named(data, &object.animations, action));
        }
    }
}

fn head(data: &Data, kind: &str, object: &Object) {
    println!("{kind} {} ({})", object.name, object.descname);
    if !object.attributes.is_empty() {
        println!("attributes: {}", named(data, &[], &object.attributes));
    }
    for animation in &object.animations {
        println!(
            "animation {}: {} {:?}, hotspot {:?}, {} ms{}",
            animation.name,
            animation.file,
            animation.frames,
            animation.hotspot,
            animation.frame_time,
            animation
                .sound
                .as_ref()
                .map_or(String::new(), |s| format!(", sound {}", s.path)),
        );
    }
}

/// Name and value of fields, one in a line.
fn fields(data: &Data, fields: &[(&str, &dyn Debug)]) {
    for (name, value) in fields {
        println!("{name}: {}", named(data, &[], value));
    }
}

fn show(data: &Data, name: &str) -> Res<()> {
    if let Some(id) = data.ware(name) {
        head(data, "ware", &data.wares[id.index()].object);
        for building in &data.buildings {
            let takes = building
                .site()
                .is_some_and(|s| s.inputs.iter().any(|i| i.0 == Item::Ware(id)));
            if takes {
                println!("used by {}", building.object.name);
            }
        }
    } else if let Some(id) = data.worker(name) {
        let worker = &data.workers[id.index()];
        head(
            data,
            &format!("{:?}", worker.kind).to_lowercase(),
            &worker.object,
        );
        fields(
            data,
            &[
                ("cost", &worker.buildcost),
                ("becomes (after experience)", &worker.becomes),
                ("vision", &worker.vision_range),
            ],
        );
        if let Some(soldier) = &worker.soldier {
            let skills = [
                ("health", &soldier.health),
                ("attack", &soldier.attack),
                ("defense", &soldier.defense),
                ("evade", &soldier.evade),
            ];
            for (name, skill) in skills {
                println!(
                    "{name}: {} to {}, and {} for each of {} levels",
                    skill.base, skill.maximum, skill.increase, skill.max_level
                );
            }
        }
        programs(data, &worker.object, &worker.programs);
    } else if let Some(id) = data.building(name) {
        building(data, &data.buildings[id.index()]);
    } else if let Some(id) = data.immovable(name) {
        let immovable = &data.immovables[id.index()];
        head(data, "immovable", &immovable.object);
        fields(
            data,
            &[
                ("size", &immovable.size),
                ("species", &immovable.species),
                ("terrain", &immovable.terrain_affinity),
                ("cost", &immovable.buildcost),
            ],
        );
        programs(data, &immovable.object, &immovable.programs);
    } else if let Some(id) = data.ship(name) {
        let ship = &data.ships[id.index()];
        head(data, "ship", &ship.object);
        fields(
            data,
            &[("capacity", &ship.capacity), ("hitpoints", &ship.hitpoints)],
        );
    } else if let Some(id) = data.critter(name) {
        let critter = &data.critters[id.index()];
        head(data, "critter", &critter.object);
        fields(
            data,
            &[
                ("size", &critter.size),
                ("carnivore", &critter.carnivore),
                ("herbivore", &critter.herbivore),
            ],
        );
        programs(data, &critter.object, &critter.programs);
    } else if let Some(id) = data.terrain(name) {
        println!("{}", named(data, &[], &data.terrains[id.index()]));
    } else if let Some(id) = data.resource(name) {
        println!("{}", named(data, &[], &data.resources[id.index()]));
    } else {
        return Err(format!("no unit '{name}'; try `find`").into());
    }
    Ok(())
}

fn building(data: &Data, building: &Building) {
    head(data, building.kind.type_name(), &building.object);
    fields(
        data,
        &[
            ("size", &building.size),
            ("cost", &building.buildcost),
            ("returned", &building.return_on_dismantle),
            ("enhancement", &building.enhancement),
            ("enhanced from", &building.enhanced_from),
            ("conquers", &building.conquers()),
            ("vision", &building.vision()),
        ],
    );
    match &building.kind {
        BuildingKind::MilitarySite(site) => {
            fields(
                data,
                &[
                    ("soldiers", &site.max_soldiers),
                    ("heals", &site.heal_per_second),
                ],
            );
        }
        BuildingKind::Warehouse(house) => {
            fields(
                data,
                &[
                    ("garrison", &house.max_garrison),
                    ("heals", &house.heal_per_second),
                ],
            );
        }
        BuildingKind::TrainingSite(_, site) => {
            fields(
                data,
                &[
                    ("soldiers", &site.soldier_capacity),
                    ("patience", &site.trainer_patience),
                ],
            );
        }
        _ => {}
    }
    let Some(site) = building.site() else {
        return;
    };
    fields(
        data,
        &[
            ("workers", &site.working_positions),
            ("inputs", &site.inputs),
        ],
    );
    for SiteProgram { descname, program } in &site.programs {
        println!("\nprogram {} ({descname})", program.name);
        for action in &program.actions {
            println!("  {}", named(data, &building.object.animations, action));
        }
    }
}

fn objects(data: &Data) -> Vec<&Object> {
    let mut out: Vec<&Object> = data.wares.iter().map(|w| &w.object).collect();
    out.extend(data.workers.iter().map(|w| &w.object));
    out.extend(data.buildings.iter().map(|b| &b.object));
    out.extend(data.immovables.iter().map(|i| &i.object));
    out.extend(data.ships.iter().map(|s| &s.object));
    out.extend(data.critters.iter().map(|c| &c.object));
    out
}

fn names(data: &Data) -> Vec<&str> {
    let mut out: Vec<&str> = objects(data).into_iter().map(|o| &*o.name).collect();
    out.extend(data.terrains.iter().map(|t| &*t.name));
    out.extend(data.resources.iter().map(|r| &*r.name));
    out
}

fn map(data: &Data, path: &Path) -> Res<()> {
    let mut files = Files::new();
    files.mount("map", path)?;
    let map = Map::read(&files, "map")?;
    let info = &map.info;
    println!("{} by {}: {}", info.name, info.author, info.description);
    println!(
        "{} x {}, theme {:?}, tags {:?}",
        info.width, info.height, info.theme, info.tags
    );
    for (player, place) in info.players.iter().zip(&map.starting_positions) {
        println!(
            "player {:?} at {place:?}, tribe {:?}",
            player.name, player.tribe
        );
    }
    println!(
        "port spaces {:?}, waterways up to {}",
        map.port_spaces, map.waterway_max_length
    );
    println!("terrains {:?}", map.terrain_names);
    for (i, name) in map.resource_names.iter().enumerate() {
        let deposits = map
            .resources
            .iter()
            .flatten()
            .filter(|d| usize::from(d.resource) == i);
        println!(
            "{name}: {}",
            deposits.map(|d| u64::from(d.amount)).sum::<u64>()
        );
    }
    let count = |of: &mut dyn Iterator<Item = u16>, names: &[String]| {
        let mut counts = vec![0; names.len()];
        of.for_each(|kind| counts[usize::from(kind)] += 1);
        let counts = names
            .iter()
            .zip(counts)
            .map(|(name, count)| format!("{count} {name}"));
        counts.collect::<Vec<_>>().join(", ")
    };
    println!(
        "immovables: {}",
        count(
            &mut map.immovables.iter().map(|i| i.kind),
            &map.immovable_names
        )
    );
    println!(
        "critters: {}",
        count(&mut map.critters.iter().map(|c| c.0), &map.critter_names)
    );
    for objective in &map.objectives {
        println!("objective {}: {}", objective.descname, objective.text);
    }
    println!("scripts {:?}", map.scripts);
    map.ids(data)?;
    Ok(())
}

fn picture(data: &Data, files: &Files, unit: &str, animation: &str, out: &Path) -> Res<()> {
    let object = objects(data)
        .into_iter()
        .find(|o| o.name == unit)
        .ok_or("no such unit")?;
    let animation = object.animation(animation).ok_or("no such animation")?;
    let sprites = sprites(files, animation, Scale::One)?;
    let (width, height) = (sprites.width, sprites.height);
    let count = sprites.frames.len() as u32;
    let mut row = Picture {
        width: width * count,
        height,
        rgba: vec![0; (width * count * height * 4) as usize],
    };
    for i in 0..count {
        let frame = sprites
            .colored(i as usize, [255, 41, 0])
            .ok_or("no such frame")?;
        for (y, line) in frame.rgba.chunks_exact(width as usize * 4).enumerate() {
            let start = (y * row.width as usize + (i * width) as usize) * 4;
            row.rgba[start..start + line.len()].copy_from_slice(line);
        }
    }
    let file = std::io::BufWriter::new(std::fs::File::create(out)?);
    let mut encoder = png::Encoder::new(file, row.width, row.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&row.rgba)?;
    println!("{count} frames of {width} x {height} pixels");
    Ok(())
}
