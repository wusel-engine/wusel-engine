// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests with the real data files: set `WUSEL_DATA_WL` to Widelands' `data`.

use std::path::PathBuf;
use std::sync::OnceLock;

use wusel_formats_wl::model::*;
use wusel_formats_wl::program::*;
use wusel_formats_wl::start::{PerWarehouse, Place, Refill, Step};
use wusel_formats_wl::{Data, Files, Options, load};

fn root() -> Option<PathBuf> {
    let root = std::env::var_os("WUSEL_DATA_WL").map(PathBuf::from);
    if root.is_none() {
        eprintln!("skipped: WUSEL_DATA_WL is not set");
    }
    root
}

/// Read once for all tests.
fn data() -> Option<&'static Data> {
    static DATA: OnceLock<Option<Data>> = OnceLock::new();
    let read = || {
        let mut files = Files::new();
        files.mount("", &root()?).unwrap();
        match load(&files, &[], &Options::default()) {
            Ok(data) => Some(data),
            Err(e) => panic!("{}", e.to_string().replace("; ", "\n")),
        }
    };
    DATA.get_or_init(read).as_ref()
}

#[test]
fn all_tribes_and_the_world_without_unknown_fields() {
    let Some(data) = data() else {
        return;
    };
    assert!(data.warnings.is_empty(), "{}", data.warnings.join("\n"));
    let tribes: Vec<&str> = data.tribes.iter().map(|t| &*t.name).collect();
    assert_eq!(
        tribes,
        ["amazons", "atlanteans", "barbarians", "empire", "frisians"]
    );
}

#[test]
fn starting_conditions() {
    let Some(data) = data() else {
        return;
    };
    for tribe in &data.tribes {
        assert_eq!(tribe.starting_conditions.len(), 8, "{}", tribe.name);
        for condition in &tribe.starting_conditions {
            assert!(!condition.descname.is_empty() && !condition.tooltip.is_empty());
            assert_eq!(
                condition.steps[0],
                Step::AllowAllWorkers,
                "{}",
                condition.script
            );
            assert!(condition.steps.len() > 1, "{}", condition.script);
        }
    }
    let tribe = data.tribe("barbarians").unwrap();
    let find = |end: &str| {
        let mut all = tribe.starting_conditions.iter();
        all.find(|c| c.script.ends_with(end)).unwrap()
    };
    let village = find("/village.lua");
    let Step::Building {
        building,
        place,
        stock,
    } = &village.steps[1]
    else {
        panic!("{:?}", village.steps[1]);
    };
    assert_eq!(*building, data.building("barbarians_headquarters").unwrap());
    assert_eq!(*place, Place::Start);
    assert!(stock.items.contains(&(data.item("log").unwrap(), 80)));
    assert!(
        stock
            .items
            .contains(&(data.item("barbarians_carrier").unwrap(), 38))
    );
    assert_eq!(stock.soldiers, [([0; 4], 5)]);
    let Step::Building { place, stock, .. } = &village.steps[2] else {
        panic!("{:?}", village.steps[2]);
    };
    assert_eq!(*place, Place::Near(8));
    assert!(stock.inputs.contains(&(data.item("iron").unwrap(), 7)));

    let hamlet = find("/poor_hamlet.lua");
    assert_eq!(
        hamlet.incompatible_with,
        ["scripting/win_conditions/hq_hunter.lua"]
    );
    let Some(Step::PoorPlace(help)) = hamlet.steps.last() else {
        panic!("{:?}", hamlet.steps);
    };
    assert_eq!(help.min_trees, 4);
    assert_eq!(help.no_rocks, [(data.ware("granite").unwrap(), 1)]);
    assert!(hamlet.steps.contains(&Step::Conquer { radius: 9 }));

    let ships = find("/new_world.lua");
    assert!(!ships.uses_starting_position);
    assert_eq!(ships.map_tags, ["seafaring"]);
    assert!(matches!(&ships.steps[1], Step::Expeditions(ships) if ships.len() == 7));

    let trade = find("/trading_outpost.lua");
    let Some(Step::Refill {
        interval: 300_000,
        rules,
    }) = trade.steps.last()
    else {
        panic!("{:?}", trade.steps);
    };
    assert_eq!(rules.len(), 9);
    let water = Refill {
        ware: data.ware("water").unwrap(),
        everywhere: true,
        limit: PerWarehouse { base: 40, each: 10 },
        add: PerWarehouse { base: 20, each: 2 },
    };
    assert_eq!(rules[0], water);
    assert!(!rules[5].everywhere);
    // The tower has one soldier, not all that fit.
    let tower = data.building("barbarians_tower").unwrap();
    let one = |step: &Step| {
        matches!(step, Step::Building { building, stock, .. }
            if *building == tower && stock.soldiers == [([0; 4], 1)])
    };
    assert!(trade.steps.iter().any(one));
}

fn worker<'a>(data: &'a Data, name: &str) -> &'a Worker {
    &data.workers[data.worker(name).unwrap().index()]
}

fn building<'a>(data: &'a Data, name: &str) -> &'a Building {
    &data.buildings[data.building(name).unwrap().index()]
}

fn wares(data: &Data, list: &[(&str, u32)]) -> Option<Wares> {
    let mut out: Wares = list
        .iter()
        .map(|(n, count)| (data.ware(n).unwrap(), *count))
        .collect();
    out.sort();
    Some(out)
}

/// Read by hand from the `init.lua` files.
#[test]
fn known_buildings() {
    let Some(data) = data() else {
        return;
    };
    let ware = |name: &str| data.ware(name).unwrap();
    let brewery = building(data, "barbarians_micro_brewery");
    assert_eq!(brewery.size, Some(BuildingSize::Medium));
    let cost = [("log", 3), ("blackwood", 2), ("granite", 3), ("reed", 2)];
    assert_eq!(brewery.buildcost, wares(data, &cost));
    let site = brewery.site().unwrap();
    let inputs = [
        (Item::Ware(ware("water")), 8),
        (Item::Ware(ware("wheat")), 8),
    ];
    assert_eq!(site.inputs, inputs);
    let main = &site.program("main").unwrap().program.actions;
    assert_eq!(main[2], SiteAction::Sleep(30_400));
    assert!(matches!(
        main[3],
        SiteAction::Animate {
            duration: 30_000,
            ..
        }
    ));
    assert_eq!(main[4], SiteAction::Produce(vec![(ware("beer"), 1)]));
    let next = brewery.enhancement.as_ref().unwrap();
    assert_eq!(next.building, data.building("barbarians_brewery").unwrap());
    assert_eq!(
        Some(next.cost.clone()),
        wares(data, &[("log", 3), ("granite", 1), ("reed", 1)])
    );
    let big = &data.buildings[next.building.index()];
    assert_eq!(big.enhanced_from, data.building("barbarians_micro_brewery"));
    assert_eq!(big.buildcost, None);

    let sentry = building(data, "barbarians_sentry");
    let BuildingKind::MilitarySite(site) = &sentry.kind else {
        panic!("{:?}", sentry.kind);
    };
    assert_eq!(
        (site.max_soldiers, site.heal_per_second, site.conquers),
        (2, 80, 6)
    );
    assert!(!site.prefer_heroes && sentry.ai.mountain_conqueror && !sentry.ai.needs_water);
    assert_eq!(
        (sentry.vision(), sentry.size),
        (10, Some(BuildingSize::Small))
    );
    assert_eq!(sentry.object.descname, "Sentry");
    let idle = sentry.object.animation("idle").unwrap();
    let sheet = Frames::Sheet {
        frames: 20,
        columns: 4,
        rows: 5,
    };
    assert_eq!(
        (idle.hotspot, idle.frame_time, &idle.frames),
        ((39, 40), 100, &sheet)
    );

    let port = building(data, "barbarians_port");
    let BuildingKind::Warehouse(house) = &port.kind else {
        panic!("{:?}", port.kind);
    };
    assert_eq!(
        (house.conquers, house.heal_per_second, house.max_garrison),
        (5, 170, 20)
    );

    let arena = building(data, "barbarians_battlearena");
    let BuildingKind::TrainingSite(site, training) = &arena.kind else {
        panic!("{:?}", arena.kind);
    };
    assert_eq!(
        (training.soldier_capacity, training.trainer_patience),
        (8, 6)
    );
    let mut trained = Vec::new();
    for program in &site.programs {
        for action in &program.program.actions {
            if let SiteAction::Train { skill, level } = action {
                trained.push((*skill, *level));
            }
        }
    }
    assert_eq!(trained, [(Skill::Evade, 1), (Skill::Evade, 2)]);

    let mine = building(data, "empire_marblemine").site().unwrap();
    let dig = &mine
        .program("a_mine_produce_granite")
        .unwrap()
        .program
        .actions[1];
    let expected = SiteAction::Mine {
        resource: data.resource("resource_stones").unwrap(),
        radius: 2,
        yields: 5000,
        when_empty: 500,
        experience_on_fail: 1700,
        notify: true,
    };
    assert_eq!(*dig, expected);
}

#[test]
fn known_workers() {
    let Some(data) = data() else {
        return;
    };
    let brewer = worker(data, "barbarians_brewer");
    assert_eq!(
        brewer.becomes,
        Some((data.worker("barbarians_brewer_master").unwrap(), 10))
    );
    let hunter = &worker(data, "empire_hunter")
        .program("hunt")
        .unwrap()
        .actions;
    let game = WorkerAction::FindObject {
        radius: Some(13),
        kind: FindKind::Bob,
        by: FindBy::Attribute(data.attribute("eatable").unwrap()),
        notify: true,
    };
    assert_eq!(hunter[0], game);
    assert_eq!(hunter[1], WorkerAction::Walk(WalkTo::Object));
    assert_eq!(hunter[3], WorkerAction::RemoveObject);
    assert_eq!((hunter.len(), &hunter[5]), (6, &WorkerAction::Return));

    let numbers =
        |skill: &SkillLevels| (skill.max_level, skill.base, skill.maximum, skill.increase);
    let soldier = worker(data, "frisians_soldier").soldier.as_ref().unwrap();
    assert_eq!(numbers(&soldier.health), (2, 12_250, 12_250, 2955));
    assert_eq!(numbers(&soldier.attack), (6, 1300, 1600, 1006));
    assert_eq!(numbers(&soldier.defense), (2, 4, 4, 16));
    assert_eq!((soldier.evade.max_level, soldier.evade.base), (0, 35));
    let soldier = worker(data, "barbarians_soldier").soldier.as_ref().unwrap();
    assert_eq!(numbers(&soldier.health), (3, 13_000, 13_000, 3000));
    assert_eq!(numbers(&soldier.attack), (5, 1200, 1600, 850));
    assert_eq!(numbers(&soldier.evade), (2, 25, 25, 16));

    let ship = &data.ships[data.tribe("empire").unwrap().ship.index()];
    assert_eq!(
        (ship.capacity, ship.hitpoints, ship.attack_accuracy),
        (30, 50_000, 60)
    );
    assert_eq!(ship.names[0], "Adriatic Sea");
}

#[test]
fn known_world() {
    let Some(data) = data() else {
        return;
    };
    let tree = &data.immovables[data.immovable("aspen_summer_old").unwrap().index()];
    assert_eq!(
        (tree.size, tree.species.as_deref()),
        (ImmovableSize::Small, Some("Aspen"))
    );
    let id = |name: &str| data.immovable(name).unwrap();
    let main = &tree.program("main").unwrap().actions;
    let dies = ImmovableAction::Transform {
        into: Become::Immovable(id("deadtree2")),
        chance: 586,
    };
    let seed = ImmovableAction::Seed {
        object: id("aspen_summer_sapling"),
        proximity: 3900,
    };
    assert!(matches!(
        main[0],
        ImmovableAction::Animate {
            duration: 1_050_000,
            ..
        }
    ));
    assert_eq!(main[1..], [dies, seed]);
    assert!(tree.object.animation("falling").unwrap().play_once);
    let water = &data.resources[data.resource("resource_water").unwrap().index()];
    assert_eq!(
        (water.max_amount, water.detectable, water.timeout_ms),
        (50, true, 300_000)
    );
    assert_eq!(water.editor_pictures.len(), 4);
    let sea = &data.terrains[data.terrain("summer_water").unwrap().index()];
    assert_eq!(sea.kind, TerrainKind::Water);
    assert_eq!(data.terrains.len(), 69);
}

/// The menus of a tribe have everything that its buildings need, and what the
/// buildings can hold is made somewhere.
#[test]
fn tribes_are_complete() {
    let Some(data) = data() else {
        return;
    };
    let mut missing = Vec::new();
    for tribe in &data.tribes {
        let wares: Vec<WareId> = tribe.wares.iter().flatten().map(|w| w.ware).collect();
        let workers: Vec<WorkerId> = tribe.workers.iter().flatten().map(|w| w.worker).collect();
        let mut made = Vec::new();
        let mut check = |building: &Building, item: Item| {
            let known = match item {
                Item::Ware(ware) => wares.contains(&ware),
                Item::Worker(worker) => workers.contains(&worker),
            };
            if !known {
                let (owner, item) = (&building.object.name, data.item_name(item));
                missing.push(format!("{}: {owner} needs {item}", tribe.name));
            }
        };
        for (id, _) in &tribe.buildings {
            let building = &data.buildings[id.index()];
            for (ware, _) in building.buildcost.iter().flatten() {
                check(building, Item::Ware(*ware));
            }
            let Some(site) = building.site() else {
                continue;
            };
            for (worker, _) in &site.working_positions {
                check(building, Item::Worker(*worker));
            }
            site.inputs.iter().for_each(|i| check(building, i.0));
            for action in site.programs.iter().flat_map(|p| &p.program.actions) {
                if let SiteAction::Produce(wares) = action {
                    made.extend(wares.iter().map(|w| w.0));
                }
            }
        }
        for id in &workers {
            for action in data.workers[id.index()]
                .programs
                .iter()
                .flat_map(|p| &p.actions)
            {
                if let WorkerAction::CreateWare(ware) = action {
                    made.push(*ware);
                }
            }
        }
        for ware in &wares {
            if !made.contains(ware) {
                missing.push(format!(
                    "{}: nobody makes {}",
                    tribe.name,
                    data.wares[ware.index()].object.name
                ));
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}
