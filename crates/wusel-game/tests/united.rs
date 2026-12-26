// SPDX-License-Identifier: GPL-3.0-or-later

//! Map scripts with the words of the Settlers United plugin (`script_api::su`): what they do,
//! that every machine comes to the same, and that nothing of it can hurt a match. They skip
//! silently when the game data is not installed.

use std::sync::{Arc, OnceLock};
use wusel_formats::{install, map::MapFile};
use wusel_game::game::Game;
use wusel_game::script::{GameSetup, ScriptOutput};

const MAP: &str = "Map/Multiplayer/4 Isles.map";

fn rules() -> Arc<wusel_game::rules::Rules> {
    static R: OnceLock<Arc<wusel_game::rules::Rules>> = OnceLock::new();
    R.get_or_init(|| Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), false).unwrap())).clone()
}

fn begin(script: &str, united: bool) -> Option<Game> {
    let dir = install::find()?;
    let path = dir.join(MAP);
    let map = MapFile::open(&path).ok()?;
    let mut setup = GameSetup::for_map_path(&map, &path, &dir);
    (setup.script, setup.united) = (Some(script.as_bytes().to_vec()), united);
    Some(Game::from_map_with(&map, rules(), setup).unwrap())
}

fn run(g: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        g.step(&[]);
    }
}

/// What the script says with `dbg.stm`.
fn lines(g: &Game) -> Vec<&str> {
    let line = |o: &'_ ScriptOutput| matches!(o, ScriptOutput::Literal(_));
    let all = g.script.outbox.iter().filter(|o| line(o));
    all.filter_map(|o| if let ScriptOutput::Literal(t) = o { Some(t.as_str()) } else { None }).collect()
}

/// Every line is something that has to be so: `is(what, is, should be)`.
const USUAL: &str = r#"
function is(what, a, b)
  if a ~= b then dbg.stm(what .. ": " .. tostring(a) .. " instead of " .. tostring(b)) end
end
function some(what, a)
  if type(a) ~= "number" or a <= 0 then dbg.stm(what .. ": " .. tostring(a)) end
end

function register_functions() end
function new_game()
  is("version", SU.VersionOK("0.4.2"), 1)
  is("newer version", SU.VersionOK("99.1"), 0)
  is("teams", SU.Game.GetNumberOfTeams(), 2)
  is("map", SU.Game.GetMapName(), "4 Isles")
  x, y = SU.Game.GetStartingPosition(1)
  is("owner", SU.Map.GetOwner(x, y), 1)

  -- beds
  local before = SU.Game.GetBeds(1)
  SU.Game.AddBeds(1, 30)
  is("beds", SU.Game.GetBeds(1), before + 30)
  Game.AddBeds(1, -10)
  is("fewer beds", SU.Game.GetBeds(1), before + 20)
  SU.Game.SetBeds(1, 50)
  is("beds of the beginning", SU.Game.GetBeds(1, 1), 50)
  is("beds of nobody", SU.Game.GetBeds(77), -1)

  -- buildings
  SU.Map.DeleteTreesInArea(x, y, 40)
  SU.Map.DeleteDecoStonesInArea(x, y, 40)
  hut = SU.Buildings.AddBuildingEx(x, y, 1, Buildings.WOODCUTTERHUT, 40)
  some("hut", hut)
  is("state of a hut", SU.Buildings.GetConstructionState(hut), 1)
  site = SU.Buildings.AddConstructionSiteEx(x, y, 1, Buildings.WOODCUTTERHUT, 40)
  some("site", site)
  is("state of a site", SU.Buildings.GetConstructionState(site), 0)
  is("no building", SU.Buildings.GetConstructionState(99999), -1)
  is("newest", SU.Buildings.GetFirstBuilding(1, Buildings.WOODCUTTERHUT), site)
  is("oldest", SU.Buildings.GetLastBuilding(1, Buildings.WOODCUTTERHUT), hut)
  is("next", SU.Buildings.GetNextBuilding(site), hut)
  is("previous", SU.Buildings.GetPreviousBuilding(hut), site)
  list = {}
  is("huts", SU.Buildings.GetBuildings(list, 1, Buildings.WOODCUTTERHUT), 2)
  is("sites", SU.Buildings.GetBuildings(list, 1, Buildings.WOODCUTTERHUT, 0), 1)
  is("the site", list[1], site)
  is("a shorter list", list[2], nil)
  is("halt", SU.Buildings.ToggleHalt(site), 1)
  is("halted", SU.Buildings.GetHaltedState(site), 1)
  is("go on", SU.Buildings.SetHaltedState(site, 0), 0)
  is("first", SU.Buildings.SetPriorityState(site, 1), 1)
  is("is first", SU.Buildings.GetPriorityState(site), 1)
  is("work area", SU.Buildings.SetWorkarea(hut, x + 3, y + 4), 1)
  local wx, wy = SU.Buildings.GetWorkarea(hut)
  is("work area x", wx, x + 3)
  is("work area y", wy, y + 4)

  -- people, goods
  is("nobody missing", SU.Settlers.AddSettlersIfNeeded(x, y, 1, Settlers.PRIEST, 3, 20), 3)
  is("somebody missing", SU.Settlers.AddSettlersIfNeeded(x, y, 1, Settlers.PRIEST, 5, 20), 2)
  is("strange land", SU.Settlers.AddSettlersIfNeeded(x, y, 2, Settlers.PRIEST, 5, 20), -1)
  is("priests", SU.Settlers.GetSettlersInArea(list, 1, Settlers.PRIEST, x, y, 30), 5)
  priest = list[1]
  is("owner of a priest", SU.Entity.GetOwner(priest), 1)
  is("kind of a priest", SU.Entity.GetType(priest), Settlers.PRIEST)
  is("half", SU.Entity.SetHealthRelative(priest, 50), SU.Entity.GetHealth(priest))
  if SU.Entity.GetHealth(priest) >= SU.Entity.GetMaxHealth(priest) then dbg.stm("still healthy") end
  SU.Entity.Delete(priest)
  is("fewer priests", SU.Settlers.GetSettlersInArea(list, 1, Settlers.PRIEST, x, y, 30), 4)
  SU.Settlers.DeleteSettlersInArea(1, Settlers.PRIEST, x, y, 30)
  is("no priests", SU.Settlers.GetSettlersInArea(list, 1, Settlers.PRIEST, x, y, 30), 0)

  -- land
  is("same place", SU.Map.GetDistanceLineOfSight(x, y, x, y), 0)
  is("ten steps", SU.Map.GetDistanceLineOfSight(x, y, x + 10, y), 10)
  is("outside", SU.Map.GetDistanceLineOfSight(x, y, -1, y), -1)
  local dx, dy = SU.Map.GetOffsets(0)
  is("middle", dx + dy, 0)
  is("first circle", SU.Map.GetRangeToLookupIdx(1), 6)

  -- numbers
  is("floor", SU.Math.floor(2.7), 2)
  is("mod", SU.Math.mod(7, 3), 1)
  is("clamp", SU.Math.clamp(12, 1, 10), 10)
  is("max", SU.Math.max(1, 9, 3), 9)
  is("sign", SU.Math.sign(-3), -1)
  if SU.Math.abs(SU.Math.sin(SU.Math.PI)) > 0.000001 then dbg.stm("sin") end

  -- words for the players
  SU.Game.ShowTextMessage("hello")
  SU.Game.ShowTextMessage("there", 8, 30, x, y)
  SU.Game.Ping(x, y, "look")
  SU.Game.PingPlayer(x, y, 2)
  is("tick", SU.Time.GetTotalTicks(), 0)
end

function later()
  is("clock", SU.Time.GetTotalSeconds(), 10)
  -- (the land of the other one)
  local bx, by = SU.Game.GetStartingPosition(2)
  SU.Map.TakeLand(1, bx, by, 3, 0)
  is("kept", SU.Map.GetOwner(bx, by), 2)
  SU.Map.TakeMap(1)
  is("taken", SU.Map.GetOwner(bx, by), 1)
  is("nothing of the other one", SU.Buildings.GetBuildings(list, 2, -1), 0)
end
"#;

#[test]
fn scripts_have_the_words_of_the_plugin() {
    let Some(mut g) = begin(USUAL, true) else { return };
    assert_eq!((lines(&g), &g.script.errors), (vec![], &vec![]));
    let texts: Vec<_> = (g.script.outbox.iter()).filter_map(|o| if let ScriptOutput::Message(t) = o { Some(t) } else { None }).collect();
    let start = (g.players[0].start.x, g.players[0].start.y);
    let told: Vec<_> = texts.iter().map(|t| (t.text.as_str(), t.seconds, t.place)).collect();
    assert_eq!(told, [("hello", 120, None), ("there", 30, Some(start)), ("look", 120, Some(start))]);
    let shown = |o: &&ScriptOutput| matches!(o, ScriptOutput::Point { .. });
    assert_eq!(g.script.outbox.iter().filter(shown).count(), 2);
    run(&mut g, 140);
    g.run_line(1, "later()");
    assert_eq!((lines(&g), &g.script.errors), (vec![], &vec![]));
    run(&mut g, 40);
    assert!(g.defeated(2) && !g.defeated(1));
}

/// Each function with nothing, with nonsense, and with what could be meant.
const EVERYTHING: &str = r#"
function register_functions() end
function new_game() end
function try(name, f)
  count = count + 1
  f()
  f(-1, -1, -1, -1, -1, -1, -1, -1)
  f(0, 0, 0, 0, 0, 0, 0, 0)
  f(1000000000, 1000000000, 1000000000, 1000000000, 1000000000, 1000000000)
  f(-1000000000, 1, -1000000000, 1, 1000000000, 1, 1000000000)
  f("a", "b", "c", "d", "e")
  f({}, {}, {}, {}, {})
  f(0.5, 1.5, 2.5, 3.5, 4.5)
  f(1, 1, 1, 1, 1, 1, 1, 1)
  f(x, y, 1, 1, 5, 1, 1, 1)
  f(1, x, y, 5, 2, 1, 1)
  f(-1, -1, x, y, 5, 2, 1, 1)
  f({}, -1, -1, x, y, 5, 2, 1)
  local id = SU.Buildings.GetFirstBuilding(1, Buildings.GUARDTOWERSMALL)
  f(id, 1, 1, 1)
  f(id, 25, 25, 25, 25)
end
function part(kind, t)
  if type(t) == "table" then
    foreach(t, function(name, f) if type(f) == "function" then try(name, f) end end)
  end
end
function all()
  count = 0
  x, y = SU.Game.GetStartingPosition(1)
  foreach(SU, part)
  if count < 160 then dbg.stm(count) end
end
"#;

#[test]
fn nothing_hurts_and_all_machines_agree() {
    let Some(mut a) = begin(EVERYTHING, true) else { return };
    let mut b = begin(EVERYTHING, true).unwrap();
    for g in [&mut a, &mut b] {
        run(g, 30);
        g.run_line(1, "all()");
        assert_eq!((lines(g), &g.script.errors), (vec![], &vec![]));
    }
    // one of them is saved on the way
    let bytes = bincode::serialize(&b).unwrap();
    let mut b: Game = bincode::deserialize(&bytes).unwrap();
    b.rebuild_derived(rules());
    for _ in 0..3 {
        run(&mut a, 100);
        run(&mut b, 100);
        assert_eq!(a.state_hash(), b.state_hash());
    }
}

#[test]
fn other_scripts_do_not_notice() {
    let plain = "function register_functions() end function new_game() Game.ShowText('SUN') end";
    let lua = |script, united| begin(script, united).map(|g| bincode::serialize(&g.script.lua).unwrap());
    let Some(before) = lua(plain, false) else { return };
    assert!(before == lua(plain, true).unwrap(), "the same tables as ever");
    // without the option such a script is as wrong as in the original
    let g = begin(USUAL, false).unwrap();
    assert!(!g.script.errors.is_empty());
}
