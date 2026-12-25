//! The tribes of Settlers III as tribes of Settlers IV (`folk`): what their
//! tables promise holds in a match. The tests skip silently when the game
//! data is not installed.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};
use wusel_formats::install;
use wusel_game::entity::{Id, Kind, PileRole};
use wusel_game::folk;
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::{building, good, task};
use wusel_game::nature::Search;
use wusel_game::randmap::{Params, map_for_path, name_of};
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};

fn rules() -> Option<Arc<Rules>> {
    static R: OnceLock<Option<Arc<Rules>>> = OnceLock::new();
    R.get_or_init(|| Some(Arc::new(Rules::load(&install::find()?, false).unwrap()))).clone()
}

/// A random map with these tribes, everybody against everybody. The first player has room for
/// everything a tribe can build that is content with little: grass and beach, as the Romans.
fn game(tribes: &[u8]) -> Option<Game> {
    static SEED: OnceLock<u32> = OnceLock::new();
    let seed = *SEED.get_or_init(|| {
        let room = |&seed: &u32| on_map(seed, &[0, 0]).is_some_and(|g| [13, 24, 44, 48].iter().all(|&b| spot(&g, 1, b).is_some()));
        (0..60).find(room).unwrap_or(0)
    });
    on_map(seed, tribes)
}

fn on_map(seed: u32, tribes: &[u8]) -> Option<Game> {
    let rules = rules()?;
    let p = Params { seed, size: 256, players: tribes.len() as u32, ..Params::default() };
    let map = map_for_path(std::path::Path::new(&name_of(&p))).unwrap();
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = 3;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < tribes.len() { Slot { team: n as u8 + 1, kind: 1 } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = tribes.to_vec();
    setup.tribes.resize(setup.slots.len(), 0);
    let g = Game::from_map_with(&map, rules, setup).unwrap();
    assert!((1..=tribes.len() as u8).all(|p| g.tribe_of(p) == tribes[p as usize - 1]), "the map gives other tribes");
    Some(g)
}

fn near(p: Pos, r: usize) -> impl Iterator<Item = Pos> {
    Spiral::get().up_to(r).iter().map(move |e| p.offset(e.dx as i32, e.dy as i32))
}

/// Where a building can stand near the start.
fn spot(g: &Game, player: u8, btype: u16) -> Option<Pos> {
    let start = g.players[player as usize - 1].start;
    near(start, 60).find(|&p| g.world.inside(p) && g.check_build(player, btype, p).is_some())
}

fn place(g: &mut Game, player: u8, btype: u16) -> Id {
    let at = spot(g, player, btype).unwrap_or_else(|| panic!("no place for {btype}"));
    g.place_finished_building(player, btype, at).unwrap()
}

/// Everything lies ready in the building.
fn fill(g: &mut Game, b: Id) {
    for p in g.entities.building(b).unwrap().piles.clone() {
        if let Some(p) = g.entities.pile_mut(p).filter(|p| p.role == PileRole::Deliver) {
            p.amount = 8;
        }
    }
}

fn soldier(g: &mut Game, player: u8, stype: u16, at: Pos) -> Id {
    let at = g.free_cell_near(at).unwrap();
    let id = g.spawn_settler(player, stype, at).unwrap();
    g.make_unit(id);
    id
}

fn until(g: &mut Game, most: u32, mut done: impl FnMut(&Game) -> bool) -> bool {
    (0..most).any(|_| {
        g.step(&[]);
        done(g)
    })
}

fn count(g: &Game, player: u8, f: impl Fn(&Kind) -> bool) -> usize {
    g.entities.iter().filter(|e| e.alive && e.owner == player && f(&e.kind)).count()
}

/// Every building has somebody to work in it who knows what to do, and his
/// work takes and gives exactly the goods for which there are piles.
#[test]
fn buildings_fit_their_people() {
    let Some(r) = rules() else { return };
    for f in folk::all() {
        let t = f.tribe as usize;
        let (houses, kin) = (&r.data.buildings[t], &r.data.buildings[f.kin as usize]);
        for (&id, b) in houses {
            let what = format!("{} {id}", f.name);
            assert_eq!(b.id, id, "{what}");
            let Some(worker) = r.data.settlers[t].get(&b.inhabitant).filter(|_| b.inhabitant > 0) else {
                assert_eq!(b.inhabitant, 0, "{what}: nobody lives there");
                continue;
            };
            for &list in b.anim_lists.iter().chain(&worker.anim_lists) {
                // (some the game's own files name without having them)
                let missing = list < 0 || r.data.job(f.kin as usize, list).is_none();
                assert!(r.data.job(t, list).is_some() || missing, "{what}: no work {list}");
            }
            if !matches!(b.house_kind, wusel_game::ids::house::WORKUP | wusel_game::ids::house::SMALLTEMPLE) {
                continue;
            }
            let goods = |t: usize| -> Option<[BTreeSet<i32>; 2]> {
                let b = r.data.buildings[t].get(&id)?;
                let lists = b.anim_lists.iter().chain(r.data.settlers[t].get(&b.inhabitant)?.anim_lists.get(1));
                let nodes = lists.filter_map(|&l| r.data.job(t, l)).flatten();
                let handled = nodes.filter(|n| matches!(n.task, task::GET_GOOD_VIRTUAL | task::PUT_GOOD_VIRTUAL)).map(|n| n.entity);
                Some([handled.filter(|&g| g > 0).collect(), b.piles.iter().map(|p| p.good).filter(|&g| g > 0).collect()])
            };
            let [handled, piles] = goods(t).unwrap();
            // (one worker of the game's files can have two trades, as the smelter)
            let two_trades = goods(f.kin as usize).is_some_and(|[handled, piles]| !handled.is_subset(&piles));
            assert!(two_trades || handled.is_subset(&piles), "{what}: works with {handled:?}, has {piles:?}");
        }
        // nothing is left of what only the kin has
        let goods = |b: &std::collections::HashMap<i32, wusel_formats::gamedata::BuildingInfo>| -> BTreeSet<i32> {
            b.values().flat_map(|b| &b.piles).filter(|p| p.kind != 4).map(|p| p.good).collect()
        };
        let own: BTreeSet<i32> = f.transport_goods().iter().map(|&g| i32::from(g)).collect();
        let strange: Vec<i32> = goods(houses).into_iter().filter(|g| *g > 0 && !own.contains(g)).collect();
        assert!(strange.is_empty(), "{}: nobody carries {strange:?}", f.name);
        assert_ne!(goods(houses), goods(kin));
    }
}

/// All their buildings can stand somewhere.
#[test]
fn every_building_can_be_built() {
    let Some(r) = rules() else { return };
    for f in folk::all() {
        let g = game(&[f.tribe, 0]).unwrap();
        let kin = game(&[f.kin, 0]).unwrap();
        let fits = |g: &Game, id: i32| spot(g, 1, id as u16).is_some();
        for (&id, b) in &r.data.buildings[f.tribe as usize] {
            let shore = matches!(building::canonical(id as u16), building::PORTA | building::SHIPYARDA);
            if shore || b.house_kind == wusel_game::ids::house::MINE || matches!(id, 5 | 31 | 32 | 49..=51 | 80) {
                continue; // (need water, a mountain, or are the Dark Tribe's)
            }
            // (the map may have no place flat enough for the largest)
            assert!(fits(&g, id) || !fits(&kin, id), "{} {id}", f.name);
        }
    }
}

/// The Romans grow what they drink themselves.
const VINEYARD: u16 = 35;

/// Where a building can stand near the start with the most sunny slopes in its reach, as grapes need them.
fn slope(g: &Game, player: u8, btype: u16) -> Option<Pos> {
    let info = g.building_info(g.tribe_of(player), btype)?;
    let (at, reach) = (g.first_work_center(player, btype)?, info.working_area_radius.max(1) as usize);
    let eco = g.eco_of(g.players[player as usize - 1].start);
    let good = |p: Pos| near(p.offset(at.0, at.1), reach).filter(|&c| g.search_target_ok(Search::VineSeedPos, c, eco)).count();
    let places = near(g.players[player as usize - 1].start, 40).filter(|&p| g.world.inside(p) && g.check_build(player, btype, p).is_some());
    places.map(|p| (good(p), p)).max_by_key(|p| p.0).map(|p| p.1)
}

/// The house that makes the drink makes it, out of its own goods.
#[test]
fn the_drink_is_made() {
    for f in folk::all() {
        let Some(mut g) = game(&[f.tribe, 0]) else { return };
        let house = *f.brewing.last().unwrap();
        let at = if house == VINEYARD { slope(&g, 1, house) } else { spot(&g, 1, house) };
        let b = g.place_finished_building(1, house, at.expect("a place")).unwrap();
        fill(&mut g, b);
        // (grapes take their time)
        let made = until(&mut g, 15_000, |g| g.players[0].produced[f.drink as usize] > 0);
        assert!(made, "{}: {:?}", f.name, g.entities.building(b).map(|b| (b.working, b.worker_inside)));
    }
}

/// The special soldier comes out of the barracks for his own weapon.
#[test]
fn the_special_soldier_is_recruited() {
    for f in folk::all() {
        let Some(mut g) = game(&[f.tribe, 0]) else { return };
        let b = place(&mut g, 1, 24);
        fill(&mut g, b);
        g.step(&[(0, Command::RecruitOrder { id: b, slot: 6, delta: 1 })]);
        let there = |g: &Game| count(g, 1, |k| matches!(k, Kind::Settler(s) if s.stype == f.fighter));
        assert!(until(&mut g, 4000, |g| there(g) > 0), "{}", f.name);
        let hp = g.max_hp(f.tribe, f.fighter);
        assert!(g.entities.iter().any(|e| matches!(&e.kind, Kind::Settler(s) if s.stype == f.fighter) && e.health == hp));
    }
}

/// Every special soldier does what only he can.
#[test]
fn the_special_soldiers_fight() {
    for f in folk::all() {
        let Some(mut g) = game(&[f.tribe, 0]) else { return };
        let at = g.players[0].start;
        let foes = [32, 32, 32].map(|s| soldier(&mut g, 2, s, at));
        let ids = [0, 1, 2].map(|_| soldier(&mut g, 1, f.fighter + 2, at));
        let caught = |g: &Game| foes.iter().any(|&i| g.unit(i).is_some_and(|u| u.frozen_until > g.tick));
        let hurt = |g: &Game| foes.iter().any(|&i| g.entities.get(i).is_none_or(|e| !e.alive || e.health < g.max_hp(0, 32)));
        let done = until(&mut g, 1500, |g| if f.fighter == folk::NETTHROWER { caught(g) } else { hurt(g) });
        assert!(done && ids.iter().any(|&i| g.entities.get(i).is_some_and(|e| e.alive)), "{}", f.name);
    }
}

/// A standard bearer heals the wounded around him, all at once. (Nobody fights here: somebody
/// nearly dead would often be shot before it is his turn.)
#[test]
fn the_standard_bearer_heals() {
    let Some(mut g) = game(&[folk::ROMANS_3, 0]) else { return };
    let open = |g: &Game, p: Pos| {
        let w = &g.world;
        w.inside(p) && w.free(p) && w.move_class(p) != wusel_game::world::cost::REPELLED && w.flags[w.idx(p)] & 0x0A == 0
    };
    let at = near(g.players[0].start, 60).find(|&p| near(p, 3).all(|c| open(&g, c))).expect("room for them");
    let bearer = soldier(&mut g, 1, folk::STANDARDBEARER + 2, at);
    // (a cell apart, so nobody steps aside)
    let wounded = [0, 2, 4].map(|d| soldier(&mut g, 1, 31, at.step(d).step(d)));
    wounded.iter().for_each(|&i| g.entities.get_mut(i).unwrap().health = 20);
    let health = |g: &Game| wounded.map(|i| g.entities.get(i).map_or(0, |e| e.health));
    let places = |g: &Game| [bearer, wounded[0], wounded[1], wounded[2]].map(|i| g.entities.get(i).map(|e| e.pos));
    assert!(until(&mut g, 1500, |g| health(g) != [20; 3]), "nobody is healed: {:?}", places(&g));
    assert!(health(&g).iter().all(|&h| h > 20), "all at once: {:?}, {:?}", health(&g), places(&g));
}

/// Every spell does something where there is something to do.
#[test]
fn spells_work() {
    for f in folk::all() {
        let Some(mut g) = game(&[f.tribe, 0]) else { return };
        let start = g.players[0].start;
        if f.spells.iter().any(|s| s.effect == folk::Effect::Pioneers) {
            let k = f.spells.iter().position(|s| s.effect == folk::Effect::Pioneers).unwrap() as u8;
            let at = near(start, 30).find(|&p| g.world.inside(p) && g.world.free(p)).unwrap();
            for _ in 0..3 {
                let p = g.free_cell_near(at).unwrap();
                let id = g.spawn_settler(2, 32, p).unwrap();
                g.make_unit(id);
            }
            g.cast_spell_free(1, k, at);
            let pioneers = count(&g, 2, |k| matches!(k, Kind::Settler(s) if s.stype == wusel_game::specialists::PIONEER));
            assert_eq!(pioneers, 3, "{}", f.name);
        }
        let slot = |e: folk::Effect| f.spells.iter().position(|s| s.effect == e).map(|k| k as u8);
        if let Some(k) = slot(folk::Effect::NoArrows) {
            let id = soldier(&mut g, 2, 32, start);
            g.cast_spell_free(1, k, start);
            assert!(g.unit(id).unwrap().no_arrows_until > g.tick, "{}", f.name);
        }
        if let Some(k) = slot(folk::Effect::CallHelp) {
            let far = g.players[1].start;
            let ids = [(); 3].map(|_| soldier(&mut g, 1, 29, far));
            let at = near(start, 20).find(|&p| g.world.inside(p) && g.world.free(p)).unwrap();
            let priest = g.spawn_settler(1, 45, at).unwrap();
            g.make_unit(priest);
            g.players[0].mana = 1000;
            g.order_spell(priest, k, far);
            assert!(until(&mut g, 600, |g| ids.iter().all(|&i| g.entities.get(i).is_some_and(|e| e.pos.dist(at) < 20))), "{}", f.name);
        }
        if let Some(k) = slot(folk::Effect::Forest) {
            let trees = |g: &Game| near(start, 12).filter(|&p| g.world.inside(p) && wusel_game::nature::is_tree(g.world.deco[g.world.idx(p)])).count();
            let before = trees(&g);
            g.cast_spell_free(1, k, start);
            assert!(trees(&g) > before, "{}", f.name);
        }
        // the gift is the first one of all
        let before = count(&g, 0, |k| matches!(k, Kind::Pile(_)));
        g.cast_spell_free(1, 0, start);
        assert!(count(&g, 0, |k| matches!(k, Kind::Pile(_))) > before || g.stock(1).iter().sum::<u32>() > 0);
        for k in 0..8 {
            g.cast_spell_free(1, k, start);
            (0..60).for_each(|_| g.step(&[]));
        }
    }
}

/// Scripts of the game know four tribes; ours answer as their kin.
#[test]
fn goods_are_their_own() {
    let c = wusel_game::script_api::convert_good;
    assert_eq!(c(folk::EGYPTIANS, 37), good::BEER, "wine");
    assert_eq!(c(folk::EGYPTIANS, 35), good::BEER, "tequila");
    assert_eq!(c(folk::EGYPTIANS, 39), 26, "a goose is a pig");
    assert_eq!(c(folk::EGYPTIANS, 6), good::SLING, "a blowgun is a sling");
    assert_eq!(c(folk::EGYPTIANS, good::STONE), good::STONE);
}

/// A computer player builds up with them, and two matches with the same
/// orders are the same match.
#[test]
fn a_computer_builds_up() {
    for f in folk::all() {
        let Some(mut g) = game(&[f.tribe, 0]) else { return };
        let mut twin = game(&[f.tribe, 0]).unwrap();
        let mut kin = game(&[f.kin, 0]).unwrap();
        for g in [&mut g, &mut twin, &mut kin] {
            g.set_ai(1, 2);
        }
        let houses = |g: &Game| count(g, 1, |k| matches!(k, Kind::Building(b) if b.site.is_none()));
        let before = houses(&g);
        for _ in 0..12_000 {
            g.step(&[]);
            twin.step(&[]);
            kin.step(&[]);
        }
        let (now, theirs) = (houses(&g), houses(&kin));
        eprintln!("{}: {before} houses, then {now}; their kin {theirs}", f.name);
        assert!(now > before && now * 2 > theirs, "{}: only {now}, their kin {theirs}", f.name);
        assert_eq!(bincode::serialize(&g).unwrap(), bincode::serialize(&twin).unwrap(), "{}", f.name);
    }
}

/// The balance editor has their numbers, and a change is for them alone.
#[test]
fn numbers_can_be_changed() {
    let Some(r) = rules() else { return };
    let stats = wusel_game::numbers::stats(&r);
    for f in folk::all() {
        let own: Vec<_> = stats.iter().filter(|s| s.tribe == Some(f.tribe)).collect();
        for word in ["sawmill.cost.boards", "warmachine.damage", "swordsman1.health", "giftspell.mana"] {
            assert!(own.iter().any(|s| s.name == word), "{}: {word}", f.name);
        }
        let mill = own.iter().find(|s| s.name == "sawmill.cost.boards").unwrap();
        let mut changes = wusel_stats::Changes::default();
        changes.set(mill, 9);
        let changed = r.with_changes(&changes);
        assert_eq!(changed.data.buildings[f.tribe as usize][&3].boards, 9);
        assert_eq!(changed.data.buildings[f.kin as usize][&3].boards, r.data.buildings[f.kin as usize][&3].boards);
    }

}
