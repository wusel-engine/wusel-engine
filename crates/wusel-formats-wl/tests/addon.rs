// SPDX-License-Identifier: GPL-3.0-or-later

//! A tiny tribe on a tiny world made for the test (`tests/tiny`), and add-ons
//! for it.

use std::path::{Path, PathBuf};

use wusel_formats_wl::addon::{self, Addon, Category, Problem, Version};
use wusel_formats_wl::model::*;
use wusel_formats_wl::program::{AnimationId, Group, ImmovableAction, SiteAction, WorkerAction};
use wusel_formats_wl::start::Step;
use wusel_formats_wl::{Data, Error, Files, Options, load};

fn tiny(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/tiny")
        .join(path)
}

fn read(addons: &[&str]) -> Result<Data, Error> {
    let mut files = Files::new();
    files.mount("", &tiny("data")).unwrap();
    let mut list = Vec::new();
    for name in addons {
        list.push(Addon::mount(&mut files, &tiny("addons").join(name)).unwrap());
    }
    load(
        &files,
        &addon::load_order(&list).unwrap(),
        &Options::default(),
    )
}

#[test]
fn tiny_tribe() {
    let data = read(&[]).unwrap();
    assert!(data.warnings.is_empty(), "{:#?}", data.warnings);
    let id = |name: &str| data.item(name).unwrap();
    let cutter = &data.workers[data.worker("cutter").unwrap().index()];
    assert_eq!(cutter.becomes, Some((data.worker("master").unwrap(), 10)));
    assert_eq!(
        cutter.buildcost,
        Some(vec![(id("axe"), 1), (id("carrier"), 1)])
    );
    assert_eq!(cutter.object.animations.len(), 13);
    let actions = &cutter.program("cut").unwrap().actions;
    assert_eq!(actions.len(), 6);
    let idle = cutter
        .object
        .animations
        .iter()
        .position(|a| a.name == "idle")
        .unwrap();
    let animate = WorkerAction::Animate {
        animation: idle as AnimationId,
        duration: 9000,
    };
    assert_eq!(actions[2], animate);
    assert_eq!(
        actions[4],
        WorkerAction::CreateWare(data.ware("log").unwrap())
    );
    let old = &data.immovables[data.immovable("tree_old").unwrap().index()];
    let main = &old.program("main").unwrap().actions;
    assert_eq!(main[1], ImmovableAction::Remove { chance: 1250 });
    let seed = ImmovableAction::Seed {
        object: data.immovable("tree_young").unwrap(),
        proximity: 8000,
    };
    assert_eq!(main[2], seed);
    // As in the original, an unknown program is the main one.
    assert_eq!(old.program("explode"), old.program("main"));
    let (carrier, master) = (
        data.worker("carrier").unwrap(),
        data.worker("master").unwrap(),
    );
    let cutter = data.worker("cutter").unwrap();
    assert!(data.can_act_as(master, cutter));
    assert!(!data.can_act_as(cutter, master) && !data.can_act_as(carrier, cutter));
    let tribe = data.tribe("dwarfs").unwrap();
    assert_eq!(tribe.starting_conditions[0].steps[0], Step::AllowAllWorkers);
    // The same data always give the same number.
    assert_eq!(data, read(&[]).unwrap());
}

#[test]
fn addons_change_data() {
    let plain = read(&[]).unwrap();
    let data = read(&["elves.wad", "snow.wad", "camp.wad"]).unwrap();
    assert_ne!(plain.fingerprint, data.fingerprint);
    // One warning: `snow` does not say what happens if it already exists.
    assert_eq!(data.warnings.len(), 1, "{:#?}", data.warnings);

    // `replace` and `skip`.
    let meadow = &data.terrains[data.terrain("meadow").unwrap().index()];
    assert_eq!(
        (&*meadow.descname, meadow.temperature),
        ("Cold meadow", 260)
    );
    assert_eq!(meadow.default_resource, None);
    let (log, flute) = (data.ware("log").unwrap(), data.ware("flute").unwrap());
    assert_eq!(data.wares[log.index()].object.descname, "Log");
    assert_eq!(data.wares[flute.index()].object.descname, "Magic flute");

    // `postload.lua`.
    let tribe = data.tribe("dwarfs").unwrap();
    let wares: Vec<_> = tribe.wares[0]
        .iter()
        .map(|w| (w.ware, w.preciousness))
        .collect();
    assert_eq!(
        wares,
        [(log, 9), (data.ware("axe").unwrap(), 1), (flute, 3)]
    );
    let hut = data.buildings[data.building("hut").unwrap().index()]
        .site()
        .unwrap();
    assert!(hut.inputs.contains(&(Item::Ware(flute), 4)));
    let main = hut.program("main").unwrap();
    assert_eq!(main.descname, "playing");
    let consume = SiteAction::Consume(vec![Group {
        items: vec![Item::Ware(flute)],
        amount: 1,
    }]);
    let expected = [
        consume,
        SiteAction::Sleep(5000),
        SiteAction::Produce(vec![(log, 2)]),
    ];
    assert_eq!(main.program.actions, expected);
    let house = &data.buildings[data.building("house").unwrap().index()];
    assert_eq!(
        house.buildcost,
        Some(vec![(data.ware("axe").unwrap(), 3), (log, 2)])
    );
    assert_eq!(
        data.workers[data.worker("cutter").unwrap().index()]
            .becomes
            .unwrap()
            .1,
        77
    );

    // The starting condition of the third add-on.
    let camp = &tribe.starting_conditions[1];
    assert_eq!((&*camp.descname, camp.steps.len()), ("Camp", 1));
}

/// Every wrong line of a unit is found and named.
#[test]
fn wrong_units() {
    let wrong = [
        (
            "tribes/buildings/hut",
            "callworker=cut",
            "callworker=cuddle",
            "cuddle",
        ),
        (
            "tribes/buildings/hut",
            "sleep=duration:20s",
            "sleep=duration:20",
            "20",
        ),
        (
            "tribes/buildings/hut",
            "sleep=duration:20s",
            "dream=duration:20s",
            "dream",
        ),
        ("tribes/buildings/hut", "needs log", "needs gold", "gold"),
        ("tribes/buildings/hut", "cutter = 1", "elf = 1", "elf"),
        (
            "tribes/buildings/hut",
            "size = \"small\"",
            "size = \"tiny\"",
            "tiny",
        ),
        (
            "tribes/workers/cutter",
            "createware=log",
            "createware=logs",
            "logs",
        ),
        (
            "tribes/workers/cutter",
            "radius:8",
            "radius:8 colour:red",
            "colour",
        ),
        (
            "tribes/workers/cutter",
            "becomes = \"master\"",
            "becomes = \"boss\"",
            "boss",
        ),
        (
            "tribes/wares/log",
            "name = \"log\"",
            "nam = \"log\"",
            "name",
        ),
        (
            "world/trees",
            "grow=tree_old",
            "grow=tree_gold",
            "tree_gold",
        ),
        ("world/trees", "chance:12.5%", "chance:101%", "101%"),
    ];
    for (folder, good, bad, named) in wrong {
        let path = format!("{folder}/init.lua");
        let text = std::fs::read_to_string(tiny("data").join(&path)).unwrap();
        let changed = text.replacen(good, bad, 1);
        assert_ne!(text, changed, "{path}: {good}");
        let mut files = Files::new();
        files.mount("", &tiny("data")).unwrap();
        files
            .mount_memory("", [(path.clone(), changed.into_bytes())].into())
            .unwrap();
        let error = load(&files, &[], &Options::default())
            .unwrap_err()
            .to_string();
        assert!(error.contains(named), "{path}: {bad}: {error}");
    }
    // Unknown fields do not stop the game, but are reported.
    let path = "tribes/wares/log/init.lua";
    let text = std::fs::read_to_string(tiny("data").join(path)).unwrap();
    let text = text.replace("icon =", "colour = 5,\n   icon =");
    let mut files = Files::new();
    files.mount("", &tiny("data")).unwrap();
    files
        .mount_memory("", [(path.to_string(), text.into_bytes())].into())
        .unwrap();
    let data = load(&files, &[], &Options::default()).unwrap();
    assert_eq!(data.warnings.len(), 1);
    assert!(data.warnings[0].contains("colour"), "{}", data.warnings[0]);
}

fn description(name: &str, category: &str, version: &str, requires: &str) -> Addon {
    let text = format!(
        "[global]\nname=_\"N\"\ndescription=_ \"D\"\nauthor=\"A\"\nversion=\"{version}\"\n\
         category=\"{category}\" # a comment\nrequires=\"{requires}\"\nmin_wl_version=\"1.1\"\n"
    );
    Addon::parse(name, &text).unwrap()
}

#[test]
fn what_a_match_needs() {
    let addons = [
        description("elves.wad", "tribes", "1.2", "snow.wad"),
        description("snow.wad", "world", "3", ""),
        description("song.wad", "ui_plugin", "1", ""),
        description("maps.wad", "maps", "1", ""),
        description("goal.wad", "win_condition", "0.1.7", ""),
    ];
    assert_eq!(addons[0].category, Category::Tribes);
    let needed = addon::needed_for_match(&addons);
    let names: Vec<&str> = needed.iter().map(|n| &*n.name).collect();
    assert_eq!(names, ["elves.wad", "snow.wad", "goal.wad"]);

    assert_eq!(addon::check(&needed, &addons), []);
    let other = [
        description("elves.wad", "tribes", "1.10", ""),
        addons[1].clone(),
    ];
    let problems = addon::check(&needed, &other);
    let wrong = Problem::WrongVersion {
        needed: needed[0].clone(),
        found: Version::parse("1.10").unwrap(),
    };
    assert_eq!(problems, [wrong, Problem::Missing(needed[2].clone())]);

    let order = addon::load_order(&addons).unwrap();
    let at = |name: &str| order.iter().position(|a| a.name == name).unwrap();
    assert!(at("snow.wad") < at("elves.wad"));
    assert_eq!(addon::load_order(&addons[..1]).unwrap_err(), ["snow.wad"]);
    let circle = [
        description("a.wad", "tribes", "1", "b.wad"),
        description("b.wad", "tribes", "1", "a.wad"),
    ];
    assert_eq!(addon::load_order(&circle).unwrap_err().len(), 2);

    let version = |text| Version::parse(text).unwrap();
    assert!(version("1.10") > version("1.9") && version("build 21") < version("1.0"));
    assert!(addons[0].supports(&version("1.2")) && !addons[0].supports(&version("1.0")));
    assert!(Version::parse("1.x").is_none() && Version::parse("").is_none());
    assert!(Addon::parse("x.wad", "[global]\nname=\"x\"\n").is_err());
}
