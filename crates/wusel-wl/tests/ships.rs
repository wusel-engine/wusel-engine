// SPDX-License-Identifier: GPL-3.0-or-later

//! Ships, ports and expeditions, on the map of the seafaring tutorial. A
//! script puts everything into its place, as in the original's own tests.

use crate::common;
use common::begin;
use std::collections::BTreeSet;
use wusel_wl::ground::{Dir, Pt, Steps, Wish};
use wusel_wl::player::{News, Sea};
use wusel_wl::script::{Main, Sources};
use wusel_wl::ship::Phase;
use wusel_wl::{Id, Order, State};

const MAP: &str = "../campaigns/tutorial03_seafaring.wmf";
/// Port spaces of this map, on two islands. (The headquarters stands on a
/// third one.)
const HOME: Pt = Pt { x: 37, y: 27 };
const FAR: Pt = Pt { x: 102, y: 36 };

const FIRST: &str = r#"
include "scripting/coroutine.lua"
include "scripting/infrastructure.lua"
game = wl.Game()
map = game.map
p = game.players[1]
p:allow_workers("all")
p:allow_buildings("all")
function port(x, y, wares, workers)
  local f = map:get_field(x, y)
  p:conquer(f, 8)
  for i, g in ipairs(f:region(3)) do if g.immovable then pcall(function() g.immovable:remove() end) end end
  local b = p:place_building("barbarians_port", f, false, true)
  b:set_wares(wares)
  b:set_workers(workers)
  return b
end
ALL = {log = 40, granite = 40, blackwood = 40, grout = 40, iron = 40, gold = 40, reed = 40, cloth = 10}
MEN = {barbarians_builder = 2, barbarians_lumberjack = 2, barbarians_carrier = 20}
-- open water beside the first port
function water(x, y)
  for i, f in ipairs(map:get_field(x, y):region(12)) do
    if f:has_caps("swimmable") and not f:has_caps("walkable") then
      local open = true
      for j, g in ipairs(f:region(1)) do open = open and g:has_caps("swimmable") end
      if open then return f end
    end
  end
end
"#;

fn with(script: &str) -> Option<State> {
    let mut s = begin(MAP, &["barbarians"], 5)?;
    let root = common::root()?;
    let mut sources = Sources::new();
    for name in ["scripting/coroutine.lua", "scripting/infrastructure.lua", "scripting/table.lua", "scripting/set.lua", "scripting/ui.lua"] {
        if let Ok(text) = std::fs::read_to_string(root.join(name)) {
            sources.insert(name.into(), text);
        }
    }
    let path = "map:scripting/init.lua";
    sources.insert(path.into(), format!("{FIRST}\n{script}"));
    s.begin_script(sources, &Main::Map { path: path.into(), player: 1, difficulty: 1, kept: Default::default() }).unwrap();
    s.step();
    calm(&s);
    Some(s)
}

fn calm(s: &State) {
    let script = s.script.as_ref().unwrap();
    assert!(script.trouble.is_empty(), "{:?}", script.trouble);
}

/// Steps until it is so; the seconds that it took.
fn until(s: &mut State, seconds: u32, what: &str, mut so: impl FnMut(&State) -> bool) -> u32 {
    let from = s.time;
    while !so(s) {
        assert!(s.time - from < seconds * 1000, "{what}: not within {seconds} s");
        s.step();
    }
    calm(s);
    println!("{what}: after {} s", (s.time - from) / 1000);
    (s.time - from) / 1000
}

fn port(s: &State, at: Pt) -> Id {
    let id = s.ground[at].standing.expect("a port").id;
    assert!(s.as_building(id).unwrap().warehouse().is_some(), "finished");
    id
}

fn only_ship(s: &State) -> Id {
    let all: Vec<Id> = s.ships(1).collect();
    assert_eq!(all.len(), 1);
    all[0]
}

fn phase(s: &State) -> Phase {
    s.as_ship(only_ship(s)).unwrap().phase
}

fn told(s: &State, what: Sea) -> usize {
    s.players[1].messages.iter().filter(|m| m.news == News::Sea(what)).count()
}

fn stock(s: &State, at: Pt, ware: &str) -> u32 {
    let item = wusel_formats_wl::model::Item::Ware(s.data.ware(ware).unwrap());
    s.as_building(port(s, at)).unwrap().warehouse().unwrap().stock(item)
}

/// A saved match goes on in the same way.
fn saved(s: &State, seconds: u32) {
    let mut a = State::load(&s.save(), s.data.clone()).unwrap();
    let mut b = State::load(&s.save(), s.data.clone()).unwrap();
    assert_eq!(s.hash(), a.hash());
    for _ in 0..seconds * 20 {
        a.step();
    }
    for _ in 0..seconds * 20 {
        b.step();
    }
    assert_eq!(a.hash(), b.hash());
}

#[test]
fn wares_and_people_cross_the_sea() {
    let Some(mut s) = with("a = port(37, 27, ALL, MEN)\nb = port(102, 36, {}, {})\nship = p:place_ship(water(37, 27))") else { return };
    let (home, far) = (port(&s, HOME), port(&s, FAR));
    let docks: BTreeSet<Option<Id>> = [home, far].map(|p| s.dock_of(p)).into();
    assert!(!docks.contains(&None) && docks.len() == 2, "each has its dock");
    until(&mut s, 60, "one fleet", |s| s.fleets().count() == 1 && s.fleets().all(|(_, f)| f.ports.len() == 2 && f.ships.len() == 1));
    // a house beside the other port, which has nothing
    let kind = s.data.building("barbarians_lumberjacks_hut").unwrap();
    let at = common::build_near(&mut s, 1, kind, FAR).expect("a place for a house");
    let took = until(&mut s, 1200, "the house stands", |s| s.ground[at].standing.is_some_and(|x| s.as_building(x.id).is_some_and(|b| b.construction().is_none())));
    assert!(took > 60);
    saved(&s, 120);
    until(&mut s, 600, "somebody works in it", |s| s.ground[at].standing.and_then(|x| s.as_building(x.id)?.production()).is_some_and(|p| p.positions.iter().all(|p| p.worker.is_some())));
}

#[test]
fn an_expedition_founds_a_port() {
    let Some(mut s) = with("a = port(37, 27, ALL, MEN)\nship = p:place_ship(water(37, 27))") else { return };
    let home = port(&s, HOME);
    let before = stock(&s, HOME, "blackwood");
    assert!(s.obey(1, &Order::Expedition(home)));
    until(&mut s, 600, "ready to sail", |s| phase(s) == Phase::Waiting);
    assert!(stock(&s, HOME, "blackwood") < before);
    assert_eq!(told(&s, Sea::Expedition), 1);
    saved(&s, 30);
    let ship = only_ship(&s);
    assert!(!s.obey(1, &Order::Land(ship)), "no port space here");
    assert!(s.obey(1, &Order::Course { ship, dir: Some(Dir::E) }));
    until(&mut s, 900, "the other island", |s| phase(s) != Phase::Scouting);
    assert_eq!((phase(&s), told(&s, Sea::Coast)), (Phase::Waiting, 1));
    assert!(s.obey(1, &Order::Around { ship, clockwise: true }));
    until(&mut s, 900, "around the island", |s| phase(s) != Phase::Scouting);
    assert_eq!((phase(&s), told(&s, Sea::SpaceFound)), (Phase::SpaceFound, 1));
    saved(&s, 10);
    assert!(s.obey(1, &Order::Land(ship)));
    until(&mut s, 60, "unloading", |s| phase(s) == Phase::Landing);
    saved(&s, 60);
    until(&mut s, 300, "the ship is free again", |s| phase(s) == Phase::Transport);
    until(&mut s, 1800, "the port stands", |s| {
        let ports = s.things().filter(|(id, _)| s.as_building(*id).is_some_and(|b| b.warehouse().is_some_and(|w| w.dock.is_some())));
        ports.count() == 2
    });
    until(&mut s, 60, "one fleet", |s| s.fleets().any(|(_, f)| f.ports.len() == 2 && f.ships.len() == 1));
}

#[test]
fn an_expedition_comes_home() {
    let Some(mut s) = with("a = port(37, 27, ALL, MEN)\nship = p:place_ship(water(37, 27))") else { return };
    let home = port(&s, HOME);
    let before = stock(&s, HOME, "blackwood");
    // while the port collects
    assert!(s.obey(1, &Order::Expedition(home)));
    until(&mut s, 60, "collecting", |s| stock(s, HOME, "blackwood") < before || phase(s) == Phase::Waiting);
    if phase(&s) == Phase::Transport {
        assert!(s.obey(1, &Order::Expedition(home)));
        until(&mut s, 60, "all back", |s| stock(s, HOME, "blackwood") == before);
        assert!(s.obey(1, &Order::Expedition(home)));
    }
    // from the ship
    until(&mut s, 600, "ready to sail", |s| phase(s) == Phase::Waiting);
    let ship = only_ship(&s);
    assert!(s.obey(1, &Order::Around { ship, clockwise: false }));
    for _ in 0..600 {
        s.step();
    }
    assert!(s.obey(1, &Order::Return(ship)));
    until(&mut s, 600, "all back", |s| stock(s, HOME, "blackwood") == before);
    assert_eq!(phase(&s), Phase::Transport);
}

#[test]
fn a_sunk_ship_takes_its_load_with_it() {
    let Some(mut s) = with("a = port(37, 27, ALL, MEN)\nship = p:place_ship(water(37, 27))") else { return };
    let home = port(&s, HOME);
    let before = stock(&s, HOME, "blackwood");
    assert!(s.obey(1, &Order::Expedition(home)));
    until(&mut s, 600, "ready to sail", |s| phase(s) == Phase::Waiting);
    let ship = only_ship(&s);
    assert!(!s.obey(2, &Order::Sink(ship)), "not theirs");
    assert!(s.obey(1, &Order::Sink(ship)));
    until(&mut s, 60, "sunk", |s| s.ships(1).next().is_none());
    assert!(stock(&s, HOME, "blackwood") < before);
    saved(&s, 60);
}

/// What needs the port goes back when it burns.
#[test]
fn a_port_burns_with_things_under_way() {
    let Some(mut s) = with("a = port(37, 27, ALL, MEN)\nb = port(102, 36, {}, {})\nship = p:place_ship(water(37, 27))") else { return };
    s.step();
    let kind = s.data.building("barbarians_lumberjacks_hut").unwrap();
    common::build_near(&mut s, 1, kind, FAR).expect("a place for a house");
    until(&mut s, 300, "on board", |s| !s.as_ship(only_ship(s)).unwrap().loads.is_empty());
    let far = port(&s, FAR);
    s.obey(1, &Order::Remove { id: far, all: true });
    until(&mut s, 600, "the ship is empty", |s| s.as_ship(only_ship(s)).unwrap().loads.is_empty());
    saved(&s, 60);
}

/// A shipyard builds ships as long as the fleet wants them.
#[test]
fn a_shipyard_builds() {
    let Some(mut s) = with(
        r#"
a = port(37, 27, ALL, MEN)
a:set_wares{blackwood = 200, log = 200, cloth = 200}
a:set_workers{barbarians_shipwright = 2}
for i, f in ipairs(water(37, 27):region(9)) do
  if not yard and f.owner == p and f:has_caps("medium") then
    local ok, x = pcall(function() return p:place_building("barbarians_shipyard", f, false, true) end)
    if ok then yard = x end
  end
end
assert(yard, "no place for a yard")
yard:set_workers(yard.valid_workers)
yard:set_inputs(yard.valid_inputs)
run(function()
  while true do
    yard:set_inputs(yard.valid_inputs)
    sleep(10000)
  end
end)
"#,
    ) else {
        return;
    };
    until(&mut s, 60 * 60, "a ship", |s| s.ships(1).next().is_some());
    assert_eq!(told(&s, Sea::NewShip), 1);
    saved(&s, 60);
}

/// A yard builds the ferry that a waterway calls for, and the ferry brings
/// wares across.
#[test]
fn a_ferry_carries_wares() {
    let Some(mut s) = with(
        r#"
hq = map:get_field(41, 43).immovable
hq:set_workers{barbarians_shipwright = 2}
hq:set_wares{log = 60, cloth = 30}
"#,
    ) else {
        return;
    };
    let hq = common::headquarters(&s, 1);
    let home = s.as_building(hq).unwrap().at;
    // two flags with nothing but water between them
    let shore = |s: &State, p: Pt| s.ground.caps_for(1, p) & wusel_wl::ground::caps::FLAG != 0 && s.ground.reach_by_ferry(p);
    let mut found = None;
    let near: Vec<Pt> = s.ground.region(home, 9).filter(|p| shore(&s, *p)).collect();
    for a in &near {
        for b in &near {
            let far = s.ground.distance(*a, *b);
            if found.is_some() || !(3..=5).contains(&far) {
                continue;
            }
            let way = s.ground.path(*a, *b, Steps::Waterway { player: 1, not: &Default::default() }, Wish::default());
            if let Some(way) = way.filter(|w| w.dirs.len() <= 5) {
                let mut p = *a;
                let wet = way.dirs[..way.dirs.len() - 1].iter().all(|d| {
                    p = s.ground.next(p, *d);
                    s.ground.swimmable(p)
                });
                if wet {
                    found = Some((*a, *b, way.dirs));
                }
            }
        }
    }
    let (a, b, dirs) = found.expect("a place for a waterway");
    println!("waterway from {a:?} to {b:?}, {} steps", dirs.len());
    assert!(s.obey(1, &Order::Flag(a)) && s.obey(1, &Order::Flag(b)));
    let door = s.as_building(hq).unwrap().flag;
    let door = s.as_flag(door).unwrap().at;
    let way = s.ground.path(a, door, Steps::Road { player: 1, caps: wusel_wl::ground::caps::WALK }, Wish::default()).expect("a road");
    assert!(s.obey(1, &Order::Road { from: a, dirs: way.dirs, waterway: false }));
    assert!(s.obey(1, &Order::Road { from: a, dirs, waterway: true }));
    let waterway = s.things().find(|(id, _)| s.as_road(*id).is_some_and(|r| r.waterway)).expect("the waterway").0;
    assert_eq!(s.boats().map(|b| b.1.calls.len()).sum::<usize>(), 1);
    // nobody else needs a ferry yard to be near
    let yard = s.data.building("barbarians_ferry_yard").unwrap();
    let by = s.ground.next(a, wusel_wl::ground::Dir::NW);
    common::build_near(&mut s, 1, yard, by).expect("a place for a yard");
    until(&mut s, 3600, "a ferry", |s| s.ferry_of(waterway).is_some());
    saved(&s, 60);
    let before = common::stock(&s, 1, "gold");
    let flag = s.ground.flag(b).unwrap();
    let gold = s.data.ware("gold").unwrap();
    s.lay_ware(flag, gold);
    until(&mut s, 300, "the ware is in the headquarters", |s| common::stock(s, 1, "gold") == before + 1);
    // without the waterway it looks for another place
    assert!(s.obey(1, &Order::Remove { id: waterway, all: false }));
    let ferry = |s: &State| s.boats().map(|b| b.1.ferries.len()).sum::<usize>();
    assert_eq!(ferry(&s), 1);
    until(&mut s, 700, "nobody needs it", |s| ferry(s) == 0);
}
