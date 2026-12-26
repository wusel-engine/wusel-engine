//! Players of another game on a real map; they skip silently when the game data is not
//! installed.

use std::sync::{Arc, OnceLock};
use wusel_formats::{install, map::MapFile};
use wusel_game::entity::Id;
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::military::bt;
use wusel_game::nature::Search;
use wusel_game::script::{GameSetup, Slot};

const ISSOS: &str = "Map/Multiplayer/Issos Brawl.map";
const GUEST: u8 = 4;

fn rules() -> Arc<wusel_game::rules::Rules> {
    static R: OnceLock<Arc<wusel_game::rules::Rules>> = OnceLock::new();
    R.get_or_init(|| Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), false).unwrap())).clone()
}

/// Everybody against everybody, the last player comes from another game.
fn game() -> Option<Game> {
    let map = MapFile::open(&install::find()?.join(ISSOS)).ok()?;
    let mut setup = GameSetup::from_map(&map);
    for (i, slot) in setup.slots.iter_mut().enumerate() {
        *slot = Slot { team: i as u8 + 1, kind: if i as u8 + 1 == GUEST { Slot::GUEST } else { 1 } };
    }
    Some(Game::from_map_with(&map, rules(), setup).unwrap())
}

fn circle(center: Pos, radius: usize, owner: u8) -> Vec<(Pos, u8)> {
    Spiral::get().up_to(radius).iter().map(|e| (center.offset(e.dx as i32, e.dy as i32), owner)).collect()
}

fn owned(g: &Game, player: u8) -> usize {
    g.world.owner.iter().filter(|&&o| o == player).count()
}

fn run(g: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        g.step(&[]);
    }
}

fn run_until(g: &mut Game, max: u32, cond: impl Fn(&Game) -> bool) -> Option<u32> {
    (0..max).find(|_| {
        g.step(&[]);
        cond(g)
    })
}

/// A tower of the guest on his land.
fn tower(g: &mut Game, btype: u16, troops: [u32; 3]) -> (Id, Pos) {
    let at = g.players[usize::from(GUEST) - 1].start;
    g.set_guest_land(&circle(at, 24, GUEST));
    let id = g.add_guest_tower(GUEST, btype, at).unwrap();
    g.set_guest_troops(id, troops);
    (id, at)
}

#[test]
fn a_guest_starts_with_nothing() {
    let Some(mut g) = game() else { return };
    assert!((1..GUEST).all(|p| owned(&g, p) > 500));
    assert_eq!(owned(&g, GUEST), 0);
    assert!(!g.entities.iter().any(|e| e.owner == GUEST));
    let start = g.players[usize::from(GUEST) - 1].start;
    let goods = g.entities.iter().filter(|e| e.pos.dist(start) < 30);
    assert_eq!(goods.filter(|e| matches!(e.kind, wusel_game::entity::Kind::Pile(_))).count(), 0);
    run(&mut g, 3000);
    assert!(!g.defeated(GUEST) && g.winner().is_none());
    g.mark_player_lost(i32::from(GUEST));
    assert!(g.defeated(GUEST));
}

#[test]
fn guests_keep_their_soldiers_and_land() {
    let Some(mut g) = game() else { return };
    let (id, at) = tower(&mut g, bt::BIG_TOWER, [2, 1, 1]);
    let room = g.tower_room(id);
    let there = g.tower_troops(id);
    assert_eq!(there.iter().sum::<u32>(), room.min(4), "room for {room}");
    let land = owned(&g, GUEST);
    run(&mut g, 2000);
    assert_eq!((g.tower_troops(id), owned(&g, GUEST)), (there, land));
    g.set_guest_troops(id, [0, 0, 2]);
    assert_eq!(g.tower_troops(id), [0, 0, 2]);

    // A tower of a player here claims what is left around it.
    let near = at.offset(30, 0);
    let own = g.place_finished_building(1, bt::SMALL_TOWER, near).unwrap();
    g.ensure_tower(own);
    let before = owned(&g, 1);
    g.add_soldier_to_start_tower(own, 29);
    let after = owned(&g, 1);
    assert!(after > before + 500);
    assert_eq!(owned(&g, GUEST), land);

    // He gets the rest as soon as the guest has lost it.
    g.remove_guest_tower(id);
    assert_eq!(owned(&g, GUEST), land, "land goes only when the other game says so");
    g.set_guest_land(&circle(at, 24, 0));
    assert_eq!(owned(&g, GUEST), 0);
    assert!(owned(&g, 1) > after + 300);
    run(&mut g, 200);
}

#[test]
fn a_guests_tower_is_taken() {
    let Some(mut g) = game() else { return };
    let (id, at) = tower(&mut g, bt::SMALL_TOWER, [1, 0, 0]);
    let near = g.free_cell_near(at.offset(4, 12)).unwrap();
    let army: Vec<Id> = (0..8)
        .map(|_| {
            let p = g.free_cell_near(near).unwrap();
            let id = g.spawn_settler(1, 31, p).unwrap();
            g.make_unit(id);
            id
        })
        .collect();
    g.step(&[(1, Command::MoveUnits { player: 1, ids: army, to: at.offset(1, 4), flags: 0 })]);
    // The first one falls, the other game sends more.
    assert!(run_until(&mut g, 6000, |g| g.mil.towers[&id].guard != 0).is_some());
    g.set_guest_troops(id, [1, 1, 0]);
    assert_eq!(g.tower_troops(id), [1, 1, 0]);
    let taken = |g: &Game| g.entities.get(id).is_some_and(|e| e.owner == 1) && g.mil.towers[&id].occupied;
    assert!(run_until(&mut g, 6000, taken).is_some());
    let before = owned(&g, 1);
    g.set_guest_land(&circle(at, 24, 0));
    assert!(owned(&g, 1) > before + 1000);
    assert!(!g.is_guest_tower(id));
    run(&mut g, 500);
}

#[test]
fn a_guest_takes_a_tower() {
    let Some(mut g) = game() else { return };
    let near = g.players[1].start;
    let id = g
        .mil
        .towers
        .iter()
        .filter(|(_, t)| t.occupied)
        .map(|(&id, _)| id)
        .filter(|&id| g.entities.get(id).unwrap().owner == 2)
        .min_by_key(|&id| g.entities.get(id).unwrap().pos.dist(near))
        .unwrap();
    while g.defender_falls(id, 0..3) {}
    assert_eq!(g.tower_troops(id).iter().sum::<u32>(), 1, "the last one stays");
    let at = g.entities.get(id).unwrap().pos;
    g.guest_takes(id, GUEST);
    assert!(g.is_guest_tower(id));
    assert_eq!(g.tower_troops(id), [0; 3]);
    g.set_guest_troops(id, [0, 2, 0]);
    assert!(g.tower_troops(id)[1] > 0);
    let before = owned(&g, 2);
    // Land without a tower stays with its last owner until somebody takes it.
    let free: Vec<_> = circle(at, 20, GUEST).into_iter().filter(|&(c, _)| !g.land_is_held(c)).collect();
    g.set_guest_land(&free);
    assert!(owned(&g, 2) < before && owned(&g, GUEST) == free.iter().filter(|(c, _)| g.world.inside(*c)).count());
    run(&mut g, 1000);
}

#[test]
fn soldiers_walk_around_things_of_guests() {
    let Some(mut g) = game() else { return };
    let at = g.players[usize::from(GUEST) - 1].start;
    let c = g.free_cell_near(at).unwrap();
    g.block_for_guests(&[(c, true)]);
    assert!(g.world.blocked(c));
    g.block_for_guests(&[(c, false)]);
    assert!(!g.world.blocked(c));
}

/// On the hills of another game there is room for houses and fields if their slopes may be as
/// steep, and the diggers get done there.
#[test]
fn houses_and_fields_on_steeper_hills() {
    let Some(mut g) = game() else { return };
    let house = rules().names().g("BUILDING_SAWMILL") as u16;
    let start = g.players[0].start;
    let near: Vec<Pos> = circle(start, 40, 1).into_iter().map(|(c, _)| c).collect();
    let eco = g.eco_of(g.free_cell_near(start).unwrap());
    let room = |g: &Game| {
        let houses = near.iter().filter(|&&c| g.check_build(1, house, c).is_some()).count();
        (houses, near.iter().filter(|&&c| g.search_target_ok(Search::GrainSeedPos, c, eco)).count())
    };
    let usual = room(&g);
    for i in 0..g.world.cells() {
        g.world.height[i] = (u32::from(g.world.height[i]) * 80 / 33).min(255) as u8;
    }
    let strict = room(&g);
    g.set_steeper(142);
    let now = room(&g);
    println!("houses and fields: {usual:?}, steeper {strict:?}, allowed {now:?}");
    assert!(strict.0 < now.0 && strict.1 < now.1);
    assert!(now.0 * 10 >= usual.0 * 9 && now.1 * 10 >= usual.1 * 9);

    g.tweaks.small_repairs = true;
    let (at, dig) = near
        .iter()
        .filter_map(|&c| Some((c, g.check_build(1, house, c)?.dig)))
        .max_by_key(|(_, dig)| dig.iter().map(|&(c, t)| g.world.height[g.world.idx(c)].abs_diff(t)).max())
        .unwrap();
    g.step(&[(1, Command::Build { player: 1, btype: house, at })]);
    let id = g.world.map_obj[g.world.idx(at)];
    let stage = |g: &Game| g.entities.building(id).and_then(|b| b.site.as_ref()).map(|s| s.stage);
    assert!(stage(&g).is_some());
    run_until(&mut g, 40_000, |g| stage(g).is_none_or(|s| s >= 4)).expect("levelled");
    let wrong = dig.iter().filter(|&&(c, t)| g.world.height[g.world.idx(c)] != t).count();
    assert_eq!(wrong, 0);
}
