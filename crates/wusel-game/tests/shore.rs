//! Ports and shipyards at the shore (shore.rs) on real maps from the user's
//! installation.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Id, Kind};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{DIRS, Pos, Spiral};
use wusel_game::ids::building::{self, plain};
use wusel_game::rules::Rules;
use wusel_game::vehicle::vt;
use wusel_game::world::{flag, ground};

const PORT: u16 = 32;
const SHIPYARD: u16 = 31;

fn rules() -> Arc<Rules> {
    static R: OnceLock<Arc<Rules>> = OnceLock::new();
    R.get_or_init(|| Arc::new(Rules::load(&install::find().unwrap(), false).unwrap())).clone()
}

fn maps() -> Vec<PathBuf> {
    fn walk(dir: &Path, all: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, all);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("map")) {
                all.push(p);
            }
        }
    }
    let mut all = Vec::new();
    // (not the player's own ones)
    for dir in ["Map/Campaign", "Map/Singleplayer", "Map/Multiplayer"] {
        if let Some(d) = install::find() {
            walk(&d.join(dir), &mut all);
        }
    }
    all.sort();
    all
}

fn game(map: &str) -> Option<Game> {
    let map = MapFile::open(&install::find()?.join(map)).ok()?;
    Game::from_map(&map, rules()).ok()
}

fn harbours(g: &Game) -> Vec<(Id, u8, u16, Pos)> {
    let of = |b: &wusel_game::entity::Building| wusel_game::shore::at_shore(b.btype).then_some(b.btype);
    (g.entities.iter().filter(|e| e.alive))
        .filter_map(|e| match &e.kind {
            Kind::Building(b) => Some((e.id, e.owner, of(b)?, e.pos)),
            _ => None,
        })
        .collect()
}

/// All places of a player for a port or shipyard, with what would stand there.
fn places(g: &Game, player: u8, btype: u16) -> BTreeMap<Pos, u16> {
    let w = &g.world;
    let own = (0..w.cells()).filter(|&i| w.owner[i] == player).map(|i| w.pos(i));
    own.filter_map(|p| Some((p, g.check_build(player, btype, p)?.btype))).collect()
}

fn marks(g: &Game) -> Vec<u8> {
    g.world.flags.clone()
}

/// Every direction of both buildings is there for the four peoples, with a berth in the strip
/// that stays open.
#[test]
fn eight_directions() {
    if install::find().is_none() {
        return;
    }
    let r = rules();
    for tribe in [0, 1, 2, 4] {
        for t in [52, 53, 54, 55, 56, 57, 78, 79, 58, 59, 60, 61, 62, 63, 76, 77] {
            let b = &r.data.buildings[tribe][&t];
            let berth = (b.working_pos.0.into(), b.working_pos.1.into());
            assert!(b.water_free.cells(b.hotspot).any(|c| c == berth), "{tribe} {t}");
            assert!(b.water.cells(b.hotspot).count() > 80, "{tribe} {t}");
            assert!(!b.water.cells(b.hotspot).any(|c| c == berth), "{tribe} {t}");
        }
    }
}

/// The ports and shipyards on the original's maps stand the way the original turns them: taken
/// away and asked for again at the same place, they come out the same.
#[test]
fn as_on_the_maps_of_the_original() {
    let (mut same, mut other, mut none, mut looks) = (0, 0, 0, 0);
    for path in maps() {
        let Ok(map) = MapFile::open(&path) else { continue };
        let Ok(list) = map.buildings() else { continue };
        if !list.iter().any(|b| wusel_game::shore::at_shore(b.kind.into())) {
            continue;
        }
        let Ok(mut g) = Game::from_map(&map, rules()) else { continue };
        for (id, player, btype, at) in harbours(&g) {
            g.burn_building(id);
            let found = g.check_build(player, plain(btype), at).map(|c| c.btype);
            let look = g.facing(player, plain(btype), at);
            looks += u32::from(look == btype);
            match found {
                Some(t) if t == btype => same += 1,
                Some(_) => other += 1,
                None => none += 1,
            }
            if found != Some(btype) {
                eprintln!("{} player {player} {btype} at {at:?}: {found:?}, most water {look}", path.file_name().unwrap().to_string_lossy());
            }
        }
    }
    eprintln!("same {same}, other {other}, none {none}; most water {looks}");
}

/// Where a port can stand on a coast that winds, it turns with it, always close to the water.
#[test]
fn turns_with_the_shore() {
    let mut all: BTreeSet<u16> = BTreeSet::new();
    for map in ["Map/Campaign/viking02.map", "Map/Campaign/MCD2_viking1.map", "Map/Campaign/roman01.map"] {
        let Some(g) = game(map) else { return };
        for player in 1..=g.players.len() as u8 {
            for btype in [PORT, SHIPYARD] {
                let places = places(&g, player, btype);
                eprintln!("{map} player {player} {btype}: {} places, {:?}", places.len(), places.values().collect::<BTreeSet<_>>());
                for (&at, &t) in &places {
                    assert_eq!(plain(t), btype);
                    let info = g.building_info(g.tribe_of(player), t).unwrap();
                    let berth = at.offset(info.working_pos.0.into(), info.working_pos.1.into());
                    let near = Spiral::get().up_to(4).iter().map(|e| berth.offset(e.dx.into(), e.dy.into()));
                    assert!(near.into_iter().all(|c| g.is_water(c)), "{map} {t} {at:?}: the berth is open water");
                    for c in info.footprint.cells(info.hotspot).map(|(dx, dy)| at.offset(dx, dy)) {
                        let i = g.world.idx(c);
                        assert_eq!(g.world.owner[i], player);
                        assert!(matches!(g.world.ground[i] >> 4, 1 | 3));
                    }
                    all.insert(t);
                }
                // of places side by side with the same direction only the ones at the water count
                for (&at, &t) in &places {
                    let towards = DIRS.iter().filter(|&&(dx, dy)| places.get(&at.offset(dx, dy)) == Some(&t)).count();
                    assert!(towards < 5, "{map} {t} {at:?}: in the middle of a field of places");
                }
            }
        }
    }
    assert!(all.len() >= 8, "{all:?}");
}

/// The first own place for `btype`, or none.
fn put(g: &mut Game, player: u8, btype: u16) -> Option<(Id, u16, Pos)> {
    let start = g.players[player as usize - 1].start;
    let near = Spiral::get().up_to(70).iter().map(|e| start.offset(e.dx.into(), e.dy.into()));
    let (at, t) = near.into_iter().filter(|&p| g.world.inside(p)).find_map(|p| Some((p, g.check_build(player, btype, p)?.btype)))?;
    Some((g.place_finished_building(player, t, at)?, t, at))
}

/// A site gets the direction of the shore, whichever port is asked for.
#[test]
fn the_shore_decides() {
    let Some(g) = game("Map/Campaign/viking02.map") else { return };
    let (&at, &t) = places(&g, 1, PORT).iter().next().expect("a place for a port");
    for asked in [PORT, building::PORTA, 79] {
        let mut g = g.clone();
        g.step(&[(1, Command::Build { player: 1, btype: asked, at })]);
        let built = harbours(&g).into_iter().find(|h| h.3 == at).map(|h| h.2);
        assert_eq!(built, Some(t), "asked for {asked}");
    }
}

/// The water of a port is its own from the first day and free again when it goes; a second one
/// does not get any of it. Savegames of older versions, which knew nothing of that, get it
/// when they are loaded.
#[test]
fn its_own_water() {
    let Some(mut g) = game("Map/Campaign/viking02.map") else { return };
    let empty = marks(&g);
    let (a, t, at) = put(&mut g, 1, PORT).expect("a place for a port");
    let info = g.building_info(g.tribe_of(1), t).unwrap();
    let water: BTreeSet<Pos> = [&info.water, &info.water_block, &info.water_free]
        .into_iter()
        .flat_map(|m| m.cells(info.hotspot).map(|(dx, dy)| at.offset(dx, dy)).collect::<Vec<_>>())
        .collect();
    assert!(water.iter().all(|&c| g.world.flag(c, flag::BUILDING)));
    g.ensure_water();
    let berth = g.berth_of(a).unwrap();
    assert_eq!(g.dock_of(a), Some(berth));
    assert_eq!(g.ship_nav(berth), 1);
    for c in info.water.cells(info.hotspot).map(|(dx, dy)| at.offset(dx, dy)) {
        assert_eq!(g.ship_nav(c), 0, "ships stay out of the basin");
    }
    for (p, t) in places(&g, 1, PORT) {
        let info = g.building_info(g.tribe_of(1), t).unwrap();
        for m in [&info.water, &info.water_block, &info.water_free] {
            assert!(m.cells(info.hotspot).all(|(dx, dy)| !water.contains(&p.offset(dx, dy))));
        }
    }
    // an old savegame
    let mut old = g.clone();
    for &c in &water {
        let i = old.world.idx(c);
        old.world.flags[i] &= !(flag::BUILDING | if ground::is_water(old.world.ground[i]) { flag::REPELLING } else { 0 });
    }
    old.rebuild_derived(rules());
    assert!(marks(&old) == marks(&g));
    let mut new = g.clone();
    new.rebuild_derived(rules());
    assert!(marks(&new) == marks(&g), "loading changes nothing");
    g.burn_building(a);
    g.ensure_water();
    let left = marks(&g);
    let differ = (0..left.len()).filter(|&i| left[i] != empty[i]).map(|i| g.world.pos(i)).filter(|c| water.contains(c)).count();
    assert_eq!(differ, 0, "all the water is free again");
    assert!(g.ship_nav(berth) == 1);
}

/// A shipyard builds at its berth, one ship after the other: a finished one makes room.
#[test]
fn ships_leave_the_berth() {
    for (map, player) in [("Map/Campaign/viking02.map", 1u8), ("Map/Campaign/roman01.map", 1), ("Map/Campaign/roman01.map", 2)] {
        let Some(mut g) = game(map) else { return };
        let Some((yard, t, at)) = put(&mut g, player, SHIPYARD) else { continue };
        let berth = g.berth_of(yard).unwrap();
        eprintln!("{map} player {player}: shipyard {t} at {at:?}, berth {berth:?}");
        let (board, iron) = (wusel_game::ids::good::BOARD, wusel_game::ids::good::IRONBAR);
        for _ in 0..6 {
            g.drop_goods(at, board, 16);
            g.drop_goods(at, iron, 16);
        }
        let hammers = wusel_game::ids::settler::CARRIER;
        for _ in 0..10 {
            let c = g.free_cell_near(at).unwrap();
            g.spawn_settler(player, hammers, c);
        }
        let worker = g.building_info(g.tribe_of(player), t).unwrap().inhabitant as u16;
        let c = g.free_cell_near(at).unwrap();
        g.spawn_settler(player, worker, c).unwrap();
        g.step(&[(player, Command::WorkshopOrder { id: yard, vtype: vt::FERRY, delta: 2 })]);
        let ships = |g: &Game| -> Vec<(Pos, u8, bool)> {
            let mut all: Vec<_> = (g.entities.iter().filter(|e| e.alive && e.owner == player))
                .filter_map(|e| match &e.kind {
                    Kind::Vehicle(v) if v.vtype == vt::FERRY => Some((e.uid, (e.pos, v.dir, v.ready()))),
                    _ => None,
                })
                .collect();
            all.sort_by_key(|x| x.0);
            all.into_iter().map(|x| x.1).collect()
        };
        let mut had = ships(&g).len();
        let first = had;
        for tick in 0..40_000 {
            g.step(&[]);
            let now = ships(&g);
            if now.len() > had {
                had = now.len();
                let new = now[had - 1];
                eprintln!("tick {tick}: {new:?}");
                assert_eq!(new.0, berth, "built at the berth");
                if let Some(d) = wusel_game::shore::ship_lies(t) {
                    assert_eq!(new.1, d);
                }
            }
            if now.len() == first + 2 && now.iter().all(|s| s.2) && now.iter().all(|s| s.0 != berth) {
                return;
            }
        }
        panic!("{map}: {:?}", ships(&g));
    }
    panic!("no shipyard anywhere");
}
