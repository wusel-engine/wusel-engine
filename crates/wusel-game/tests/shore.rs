//! Ports and shipyards at the shore (shore.rs) on real maps from the user's
//! installation.

use std::collections::{BTreeMap, BTreeSet};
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

/// A map on which player 1 has long shores from the start.
const SHORES: &str = "Map/Multiplayer/Choices.map";

fn rules() -> Arc<Rules> {
    static R: OnceLock<Arc<Rules>> = OnceLock::new();
    R.get_or_init(|| Arc::new(Rules::load(&install::find().unwrap(), false).unwrap())).clone()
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
    g.world.flags.to_vec()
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

/// Maps name one of the eight, and that is what stands there, wherever the water is.
#[test]
fn maps_say_the_direction() {
    let mut n = 0;
    for name in ["Map/Campaign/AO_trojan09.map", "Map/Campaign/MCD2_roman1.map", "Map/Campaign/MCD2_trojan1.map"] {
        let Some(map) = install::find().and_then(|d| MapFile::open(&d.join(name)).ok()) else { continue };
        let g = Game::from_map(&map, rules()).unwrap();
        let there: BTreeMap<_, _> = harbours(&g).into_iter().map(|h| (h.3, h.2)).collect();
        for b in map.buildings().unwrap().iter().filter(|b| wusel_game::shore::at_shore(b.kind.into())) {
            assert_eq!(there.get(&Pos::new(b.x.into(), b.y.into())), Some(&u16::from(b.kind)), "{name}");
            n += 1;
        }
    }
    assert!(n >= 10 || install::find().is_none(), "{n}");
}

/// Where a port can stand on a coast that winds, it turns with it, always close to the water.
#[test]
fn turns_with_the_shore() {
    let mut all: BTreeSet<u16> = BTreeSet::new();
    for map in ["Choices", "Rivers", "Stripeland", "Countdown", "Oasis", "Dollar"] {
        let Some(g) = game(&format!("Map/Multiplayer/{map}.map")) else { return };
        for player in 1..=g.players.len().min(4) as u8 {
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
    assert!(all.len() >= 14, "{all:?}");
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
    let Some(g) = game(SHORES) else { return };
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
    let Some(mut g) = game(SHORES) else { return };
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

/// What only lies in the water (weed, wrecks, flat reefs) is in nobody's way. High reefs are, and
/// around those that a map brings along, where it closes the water, it is as shallow as at land.
#[test]
fn reefs_and_weed() {
    let Some(mut g) = game(SHORES) else { return };
    let (&at, &t) = places(&g, 1, PORT).iter().next().expect("a place for a port");
    let info = g.building_info(g.tribe_of(1), t).unwrap();
    let berth = at.offset(info.working_pos.0.into(), info.working_pos.1.into());
    let own: BTreeSet<Pos> = [&info.water, &info.water_block, &info.water_free]
        .into_iter()
        .flat_map(|m| m.cells(info.hotspot).map(|(dx, dy)| at.offset(dx, dy)).collect::<Vec<_>>())
        .collect();
    let near = Spiral::get().up_to(4).iter().map(|e| berth.offset(e.dx.into(), e.dy.into()));
    let beside = near.into_iter().filter(|c| !own.contains(c)).last().expect("water near the berth that is not the port's");
    let open = |g: &mut Game| {
        for c in [berth, beside] {
            g.world.note_ground(g.world.idx(c));
        }
        g.ensure_water();
        (g.ship_nav(berth), g.ship_nav(beside) > 0, g.check_build(1, PORT, at).map(|c| c.btype) == Some(t))
    };
    let was = open(&mut g);
    assert_eq!(was, (1, true, true));
    for weed in [55, 108, 110, 163, 166, 171] {
        for c in [berth, beside] {
            let i = g.world.idx(c);
            g.world.deco[i] = weed;
        }
        assert_eq!(open(&mut g.clone()), was, "{weed}");
    }
    let (i, k) = (g.world.idx(berth), g.world.idx(beside));
    (g.world.deco[i], g.world.deco[k]) = (0, 0);
    // a script's reef closes its own cell only
    let mut reef = g.clone();
    reef.world.deco[k] = 107;
    assert_eq!(open(&mut reef), (1, false, true));
    reef.world.deco[i] = 109;
    assert_eq!(open(&mut reef), (0, false, false));
    // the closed water of a map
    g.world.flags[k] |= flag::REPELLING;
    let (nav, there, fits) = open(&mut g);
    assert!(nav != 1 && !there && !fits, "{nav} {there} {fits}");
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
