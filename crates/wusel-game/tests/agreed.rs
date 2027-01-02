//! What people agree on before a match (`wusel_game::agreed`), on real maps; skipped silently
//! when the game data is not installed.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};
use wusel_formats::{install, map::MapFile};
use wusel_game::agreed::{Agreed, TOWN_RESTS};
use wusel_game::entity::{Activity, Building, Id, Kind, PileRole, Settler};
use wusel_game::game::{Command, Game, TICKS_PER_SECOND};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::military::{MilEvent, SQUAD_LEADER, bt};
use wusel_game::notices::Notice;
use wusel_game::rng::Rand16;
use wusel_game::script::{GameSetup, ScriptOutput, Slot};
use wusel_game::vehicle::vt;
use wusel_game::wall;

const ISSOS: &str = "Map/Multiplayer/Issos Brawl.map";
const RUSH: &str = "Map/Multiplayer/Rush Puppy.map";
const SWORDSMAN: u16 = 29;
const THIEF: u16 = 48;
const PEACE: Agreed = Agreed { peace: 2, axis: false, mines: 0, endless_fish: false, ground: 0, allied_ferries: false, leader_for_all: false, statistics: 0, given_up: 0, wall: 0, later: 0 };

fn rules() -> Arc<wusel_game::rules::Rules> {
    static R: OnceLock<Arc<wusel_game::rules::Rules>> = OnceLock::new();
    R.get_or_init(|| Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), false).unwrap())).clone()
}

/// Everybody against everybody.
fn game(map: &str, agreed: Agreed) -> Option<Game> {
    let map = MapFile::open(&install::find()?.join(map)).inspect_err(|e| eprintln!("skipped: {map}: {e}")).ok()?;
    let mut g = Game::from_map(&map, rules()).unwrap();
    for (i, mp) in g.mil.players.iter_mut().enumerate() {
        mp.alliance = i as u8 + 1;
    }
    g.tweaks.agreed = agreed;
    Some(g)
}

/// A free game of these tribes on a map for several, in these teams.
fn free_game(tribes: &[u8], teams: &[u8], kind: u8, agreed: Agreed) -> Option<Game> {
    free_game_of(tribes, teams, &vec![kind; tribes.len()], agreed)
}

fn free_game_of(tribes: &[u8], teams: &[u8], kinds: &[u8], agreed: Agreed) -> Option<Game> {
    let map = wusel_game::randmap::open_map(&install::find()?.join("Map/Multiplayer/Rush Me.map")).ok()?;
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = 2;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < tribes.len() { Slot { team: teams[n], kind: kinds[n] } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = tribes.to_vec();
    setup.tribes.resize(setup.slots.len(), 0);
    let mut g = Game::from_map_with(&map, rules(), setup).unwrap();
    g.tweaks.agreed = agreed;
    Some(g)
}

fn run(g: &mut Game, ticks: u32) {
    (0..ticks).for_each(|_| g.step(&[]));
}

fn until(g: &mut Game, most: u32, mut done: impl FnMut(&Game) -> bool) -> bool {
    (0..most).any(|_| {
        g.step(&[]);
        done(g)
    })
}

fn near(p: Pos, r: usize) -> impl Iterator<Item = Pos> {
    Spiral::get().up_to(r).iter().map(move |e| p.offset(e.dx.into(), e.dy.into()))
}

fn spawn(g: &mut Game, player: u8, stype: u16, at: Pos) -> Id {
    let p = g.free_cell_near(at).expect("free cell");
    let id = g.spawn_settler(player, stype, p).unwrap();
    g.make_unit(id);
    id
}

/// An open cell near `p` where people can walk to from around `p`, with as much room as there is.
fn open_cell(g: &Game, p: Pos) -> Pos {
    let sector = near(p, 12).filter(|&c| g.world.inside(c) && g.world.free(c)).map(|c| g.tiling().sector(&g.world, c)).find(|&s| s != 0);
    let is_free = |n: Pos| g.world.inside(n) && g.world.free(n) && g.world.flags[g.world.idx(n)] & 0x0A == 0;
    let open = |c: Pos, room: usize| near(c, room).all(is_free);
    let find = |room| near(p, 40).find(|&c| open(c, room) && Some(g.tiling().sector(&g.world, c)) == sector);
    [3, 2, 1].into_iter().find_map(find).expect("open cell")
}

fn clear_units_near(g: &mut Game, p: Pos, r: i32) {
    let away = |id: &Id| g.unit(*id).is_some_and(|u| !u.inside) && g.entities.get(*id).is_some_and(|e| e.pos.dist(p) <= r);
    let ids: Vec<Id> = g.mil.units.keys().copied().filter(away).collect();
    ids.into_iter().for_each(|id| g.remove_from_map(id));
}

fn towers_of(g: &Game, player: u8) -> Vec<Id> {
    g.mil.towers.keys().copied().filter(|&id| g.entities.get(id).is_some_and(|e| e.alive && e.owner == player)).collect()
}

fn pos(g: &Game, id: Id) -> Pos {
    g.entities.get(id).unwrap().pos
}

/// Who is alive, and how well, among people, vehicles and houses.
fn health(g: &Game) -> BTreeMap<Id, i32> {
    g.entities.iter().filter(|e| e.alive && !matches!(e.kind, Kind::Pile(_) | Kind::Deco(_))).map(|e| (e.id, e.health)).collect()
}

fn hurt(before: &BTreeMap<Id, i32>, g: &Game, ids: &[Id]) -> bool {
    ids.iter().any(|id| g.entities.get(*id).is_none_or(|e| !e.alive || e.health < before[id]))
}

/// Two parties in the open, right beside each other.
fn standoff(agreed: Agreed) -> Option<(Game, Vec<Id>)> {
    let mut g = game(ISSOS, agreed)?;
    let a = open_cell(&g, g.players[0].start);
    let b = open_cell(&g, a.offset(8, 4));
    clear_units_near(&mut g, a, 40);
    let mut all = Vec::new();
    for _ in 0..4 {
        all.push(spawn(&mut g, 1, SWORDSMAN, a));
        all.push(spawn(&mut g, 2, 31, b));
    }
    all.push(spawn(&mut g, 2, 32, b)); // an archer
    Some((g, all))
}

#[test]
fn the_peace_ends_on_its_tick() {
    let Some((mut g, all)) = standoff(PEACE) else { return };
    let end = 120 * TICKS_PER_SECOND;
    assert_eq!(g.peace_ends(), end);
    let before = health(&g);
    let mut heard = Vec::new();
    while g.tick < end {
        assert!(g.peace() && !g.at_war(1, 2) && g.enemies(1, 2));
        g.step(&[]);
        heard.extend(g.notices.iter().filter(|n| matches!(n.2, Notice::PeaceEnds | Notice::PeaceOver)).map(|n| (g.tick, n.0, n.2)));
        assert!(!hurt(&before, &g, &all), "somebody was hurt at {} of {end}", g.tick);
        assert!(!g.mil.events.iter().any(|e| matches!(e, MilEvent::Missile { .. } | MilEvent::Died { .. })));
    }
    assert!(!g.peace() && g.at_war(1, 2));
    let of_one: Vec<(u32, Notice)> = heard.iter().filter(|h| h.1 == 1).map(|h| (h.0, h.2)).collect();
    eprintln!("told: {of_one:?}, the end {end}");
    assert_eq!(of_one.len(), 2);
    assert!(of_one[0].1 == Notice::PeaceEnds && of_one[1].1 == Notice::PeaceOver);
    assert!(until(&mut g, 1500, |g| hurt(&before, g, &all)), "nobody fights after the peace");
}

#[test]
fn without_an_agreement_they_fight_at_once() {
    let Some((mut g, all)) = standoff(Agreed::default()) else { return };
    let before = health(&g);
    assert!(until(&mut g, 600, |g| hurt(&before, g, &all)));
}

/// Peace for the whole match, as `peaceful` gives it.
#[test]
fn it_can_last_for_ever() {
    let Some((mut g, all)) = standoff(Agreed { peace: u16::MAX, ..PEACE }) else { return };
    let before = health(&g);
    run(&mut g, 4000);
    assert!(g.peace() && !hurt(&before, &g, &all));
}

/// Soldiers may stand before the enemy's door, and they storm it when the peace is over.
#[test]
fn towers_are_safe_until_then() {
    let Some(mut g) = game(ISSOS, PEACE) else { return };
    let target = towers_of(&g, 4).into_iter().min_by_key(|&t| pos(&g, t).dist(Pos::new(134, 159))).unwrap();
    let at = pos(&g, target);
    let field = open_cell(&g, at.offset(6, 10));
    let army: Vec<Id> = (0..8).map(|_| spawn(&mut g, 1, 31, field)).collect();
    let land = |g: &Game| g.world.owner.iter().filter(|&&o| o == 4).count();
    let before = land(&g);
    g.step(&[(1, Command::MoveUnits { player: 1, ids: army.clone(), to: at.offset(1, 4), flags: 0 })]);
    while g.peace() {
        g.step(&[]);
        assert!(g.entities.get(target).is_some_and(|e| e.owner == 4) && land(&g) == before);
    }
    assert!(army.iter().any(|&id| pos(&g, id).dist(at) < 10), "they may go there");
    let to = at.offset(1, 4);
    g.step(&[(1, Command::MoveUnits { player: 1, ids: army, to, flags: 0 })]);
    assert!(until(&mut g, 6000, |g| g.entities.get(target).is_some_and(|e| e.owner == 1)));
}

/// A tower at the border takes free land only, also when it stands there first.
#[test]
fn a_new_tower_leaves_enemies_their_land() {
    let owners = |peace: u16| -> Option<(usize, usize)> {
        let mut g = game(ISSOS, Agreed { peace, ..Agreed::default() })?;
        // the place of player 1 nearest to the land of somebody else
        let foreign: Vec<Pos> = (0..g.world.cells()).filter(|&i| g.world.owner[i] > 1).map(|i| g.world.pos(i)).step_by(7).collect();
        let start = g.players[0].start;
        let sites: Vec<Pos> = near(start, 70).filter(|&c| g.world.inside(c) && g.check_build(1, 47, c).is_some()).collect();
        let at = sites.into_iter().min_by_key(|c| foreign.iter().map(|f| f.dist(*c)).min().unwrap()).expect("a site");
        // theirs from here on, as far as it reaches
        for c in near(at, 25).filter(|c| c.dist(at) > 14) {
            if g.world.inside(c) {
                let i = g.world.idx(c);
                g.world.owner[i] = 2;
            }
        }
        let count = |g: &Game| near(at, 25).filter(|&c| g.world.inside(c) && g.world.owner_at(c) == 2).count();
        let before = count(&g);
        let id = g.place_finished_building(1, 47, at).expect("a tower");
        assert!(g.ensure_tower(id), "it is a tower");
        g.add_soldier_to_start_tower(id, SWORDSMAN);
        run(&mut g, 60);
        Some((before, count(&g)))
    };
    let Some((before, after)) = owners(2) else { return };
    let (then, war) = owners(0).unwrap();
    eprintln!("land of the enemy near a new tower: {before} → {after} in peace, {then} → {war} at war");
    assert_eq!(before, after);
    assert!(war < then, "at war it takes some");
}

#[test]
fn war_machines_and_warships_wait() {
    let Some(mut g) = game("Map/Campaign/roman01.map", PEACE) else { return };
    g.ensure_water();
    let tower = towers_of(&g, 2)[0];
    let tp = pos(&g, tower);
    let fits = |g: &Game, c: Pos| g.wheeler_fits(c, 0) && g.wheeler_passable(c);
    let cell = near(tp, 16).find(|&c| c.dist(tp) >= 10 && fits(&g, c)).expect("room near the tower");
    let machine = g.add_vehicle(1, vt::WARMACHINE, cell, -1).unwrap();
    let place = near(cell, 12).find(|&c| c.dist(cell) >= 6 && fits(&g, c)).unwrap();
    let other = g.add_vehicle(2, vt::WARMACHINE, place, -1).unwrap();
    g.entities.vehicle_mut(machine).unwrap().ammo = 32;
    let before = health(&g);
    g.step(&[(1, Command::VehicleAttack { player: 1, ids: vec![machine], at: tp })]);
    while g.peace() {
        g.step(&[]);
        assert!(!hurt(&before, &g, &[tower, machine, other]) && g.shots_left(machine) == 32, "a shot at {}", g.tick);
    }
    assert!(until(&mut g, 3000, |g| hurt(&before, g, &[tower, other])));

    let mut g = game("Map/Campaign/viking02.map", PEACE).unwrap();
    g.ensure_water();
    let start = g.players[0].start;
    let sea = |g: &Game, c: Pos| g.ship_nav(c) == 1;
    let a = Spiral::get().entries.iter().map(|e| start.offset(e.dx.into(), e.dy.into())).find(|&c| sea(&g, c) && sea(&g, c.offset(12, 0)));
    let a = a.expect("open water");
    let ships: Vec<Id> = [(1, a), (2, a.offset(12, 0))].map(|(p, c)| g.add_vehicle(p, vt::WARSHIP, c, -1).unwrap()).into();
    for (p, s) in [(1u8, ships[0]), (2, ships[1])] {
        g.players[usize::from(p) - 1].mana = 600;
        g.entities.vehicle_mut(s).unwrap().ammo = 90;
    }
    let before = health(&g);
    while g.peace() {
        g.step(&[]);
        assert!(!hurt(&before, &g, &ships), "a ship was hit at {}", g.tick);
    }
    assert!(until(&mut g, 4000, |g| hurt(&before, g, &ships)));
}

/// Spells against others are not cast, and cost nothing; those for oneself are.
#[test]
fn no_spells_against_others() {
    let Some(mut g) = game(ISSOS, PEACE) else { return };
    g.players[0].tribe = 0;
    let a = open_cell(&g, g.players[0].start);
    clear_units_near(&mut g, a, 40);
    let priest = spawn(&mut g, 1, 45, a);
    let target = open_cell(&g, a.offset(8, 0));
    let victims: Vec<Id> = (0..3).map(|_| spawn(&mut g, 2, SWORDSMAN, target)).collect();
    for u in &victims {
        g.mil.units.get_mut(u).unwrap().frozen_until = 10_000;
    }
    g.players[0].mana = 100;
    let before = health(&g);
    let cast = Command::CastSpell { priest, spell: 5, at: target };
    g.step(&[(1, cast.clone())]);
    while g.peace() {
        g.step(&[]);
    }
    assert!(g.players[0].mana == 100 && !hurt(&before, &g, &victims));
    g.step(&[(1, cast)]);
    run(&mut g, 200);
    assert!(g.players[0].mana < 100 && hurt(&before, &g, &victims));
    let against: Vec<Vec<u8>> = [0u8, 1, 2, 4].iter().map(|&t| (0..8).filter(|&k| Game::spell_against(t, k)).collect()).collect();
    eprintln!("spells against others: {against:?}");
    assert!(against.iter().all(|a| !a.is_empty() && a.len() < 8));
}

/// Thieves and saboteurs find nothing to do on foreign land.
#[test]
fn thieves_and_saboteurs_have_no_work() {
    let work = |agreed: Agreed| -> Option<(bool, bool)> {
        let mut g = game(ISSOS, agreed)?;
        let sector = |g: &Game, c: Pos| g.tiling().sector(&g.world, c);
        // goods on their land, out of sight of all towers, and a thief beside them
        let towers: Vec<Pos> = [1, 2].iter().flat_map(|&p| towers_of(&g, p)).map(|id| pos(&g, id)).collect();
        let is_free = |g: &Game, c: Pos| g.world.inside(c) && g.world.free(c);
        let field = near(g.players[1].start, 70).find(|&c| towers.iter().all(|t| t.dist(c) >= 40) && near(c, 3).all(|n| is_free(&g, n)));
        let field = field.expect("a quiet place");
        for c in near(field, 12) {
            if g.world.inside(c) {
                let i = g.world.idx(c);
                g.world.owner[i] = 2;
            }
        }
        clear_units_near(&mut g, field, 40);
        g.create_pile(field, 1, 8, PileRole::Anywhere, 0);
        let home = near(field, 8).find(|&c| c.dist(field) >= 5 && is_free(&g, c) && sector(&g, c) == sector(&g, field)).expect("a cell beside it");
        let hut = near(g.players[1].start, 40).find(|&c| g.world.inside(c) && g.check_build(2, 1, c).is_some()).expect("a site");
        let hut = g.place_finished_building(2, 1, hut).unwrap();
        let at = pos(&g, hut);
        let mut send = |stype: u16, from: Pos| {
            let c = g.free_cell_near(from).unwrap();
            g.spawn_settler(1, stype, c).unwrap()
        };
        let (thief, saboteur) = (send(48, home), send(46, at.offset(0, 4)));
        let before = health(&g);
        let order = |id: Id, to: Pos| (1, Command::MoveSpecialists { player: 1, ids: vec![id], to });
        g.step(&[order(thief, field), order(saboteur, at)]);
        let (mut stolen, mut broken) = (false, false);
        for _ in 0..6000 {
            g.step(&[]);
            stolen |= g.entities.settler(thief).is_some_and(|s| s.carrying != 0);
            broken |= hurt(&before, &g, &[hut]);
            if stolen && broken {
                break;
            }
        }
        Some((stolen, broken))
    };
    let Some(peace) = work(Agreed { peace: 10, ..PEACE }) else { return };
    assert_eq!(peace, (false, false));
    assert_eq!(work(Agreed::default()), Some((true, true)), "at war they do");
}

/// Saved and loaded in the middle, everything goes on as it would have.
#[test]
fn it_goes_on_after_loading() {
    for (wall, later) in [(wall::OFF, 0), (wall::TEAMS, 1)] {
        let Some((mut a, _)) = standoff(Agreed { mines: 3, statistics: 1, given_up: 2, wall, later, ..PEACE }) else { return };
        run(&mut a, 900);
        assert_eq!(a.wall_stands(), wall != wall::OFF);
        let mut b: Game = bincode::deserialize(&bincode::serialize(&a).unwrap()).unwrap();
        b.rebuild_derived(rules());
        assert_eq!((b.tweaks.agreed, b.peace_left(), b.wall_stands()), (a.tweaks.agreed, a.peace_left(), a.wall_stands()));
        for _ in 0..1600 {
            a.step(&[]);
            b.step(&[]);
        }
        assert!(!a.peace() && !a.wall_stands());
        assert_eq!(a.state_hash(), b.state_hash());
    }
}

/// Soldiers beside a barracks, for a computer player.
fn arm(g: &mut Game, p: u8, soldiers: usize) {
    let start = g.players[usize::from(p) - 1].start;
    let sp = Spiral::get();
    let ring: Vec<Pos> = sp.entries[sp.first(14)..sp.last(14)].iter().map(|e| start.offset(e.dx.into(), e.dy.into())).collect();
    let ring: Vec<Pos> = ring.into_iter().filter(|&c| g.world.free(c) && g.world.owner_at(c) == p).collect();
    for k in 0..soldiers {
        spawn(g, p, if k % 3 == 2 { 32 } else { SWORDSMAN }, ring[(k * ring.len() / soldiers) % ring.len()]);
    }
}

/// Computer players keep the peace, gather meanwhile, and are there soon after it: as a rule, one
/// of them may lose his way or wait for more.
#[test]
fn computers_keep_it_and_plan_for_it() {
    let first_blood = |peace: u16, chance: u32| -> Option<(u32, u32)> {
        let mut g = game(RUSH, Agreed { peace, ..Agreed::default() })?;
        g.rng = Rand16::new(Rand16::GAME_SEED + chance);
        for p in 1..=2 {
            arm(&mut g, p, 24);
            g.set_ai(p, 2);
            g.ai_set_var(p, "AttackDelay", [1, 1, 1]);
            g.ai_set_var(p, "AttackThresholdPartial", [50, 50, 50]);
            g.ai_set_var(p, "AttackThresholdTotal", [50, 50, 50]);
        }
        let end = g.peace_ends();
        let mut set_out = 0;
        while g.tick < end + 14_000 {
            g.step(&[]);
            let attacks = |g: &Game| g.ai.players.iter().filter_map(|p| p.mil.as_ref()).any(|m| m.attack.state >= 2);
            if set_out == 0 && attacks(&g) {
                set_out = g.tick;
            }
            let killed = g.mil.players.iter().map(|m| m.kills).sum::<u32>();
            assert!(killed == 0 || g.tick >= end, "killed in peace at {} of {end}", g.tick);
            if killed > 0 {
                return Some((end, g.tick));
            }
        }
        eprintln!("no fight; an attack at {set_out}");
        Some((end, g.tick))
    };
    let Some((end, first)) = first_blood(10, 0) else { return };
    let (without, mut all) = std::thread::scope(|s| {
        let others: Vec<_> = (1..5).map(|n| s.spawn(move || first_blood(10, n).unwrap().1)).collect();
        (first_blood(0, 0).unwrap().1, others.into_iter().map(|t| t.join().unwrap()).chain([first]).collect::<Vec<_>>())
    });
    all.sort_unstable();
    eprintln!("first dead at {all:?}, the peace until {end}; without it at {without}");
    assert!(all[2] < end + 9000, "they come soon: {all:?} after {end}");
}

/// The Dark Tribe as an opponent of the rules keeps it as well.
#[test]
fn the_dark_tribe_keeps_it() {
    let Some(mut g) = free_game(&[3, 0], &[1, 2], 1, Agreed { peace: 5, ..Agreed::default() }) else { return };
    g.set_ai(1, 3);
    let at = open_cell(&g, g.players[1].start);
    let shamans: Vec<Id> = (0..3).map(|_| spawn(&mut g, 1, wusel_game::dark::SHAMAN, at)).collect();
    let warriors: Vec<Id> = (0..4).map(|_| spawn(&mut g, 1, SWORDSMAN, at)).collect();
    let own = |g: &Game| g.entities.iter().filter(|e| e.alive && e.owner == 2 && matches!(e.kind, Kind::Settler(_) | Kind::Building(_))).count();
    let land = |g: &Game| g.world.owner.iter().filter(|&&o| o == 2).count();
    let dark = |g: &Game| (0..g.world.cells()).filter(|&i| g.world.owner[i] == 2 && g.world.flags[i] & wusel_game::world::flag::DARK != 0).count();
    let (people, cells) = (own(&g), land(&g));
    g.players[0].mana = 500;
    while g.peace() {
        if g.tick % 200 == 50 {
            let orders: Vec<_> = shamans.iter().map(|&s| (1, Command::DarkShamanCast { shaman: s, spell: 0, at })).collect();
            g.step(&orders);
        } else {
            g.step(&[]);
        }
        assert!(own(&g) >= people && land(&g) >= cells && dark(&g) == 0, "at {}", g.tick);
    }
    let _ = warriors;
}

// ---- the axis ----

#[test]
fn everybody_stays_on_their_side() {
    let Some(mut g) = game(RUSH, Agreed { axis: true, ..PEACE }) else { return };
    let (home, away) = (g.players[0].start, g.players[1].start);
    assert_eq!((g.side_at(home), g.side_at(away)), (Some(1), Some(2)));
    assert!(!g.beyond_axis(1, away), "what the map gives them is theirs");
    g.step(&[]);
    assert!(g.beyond_axis(1, away) && g.beyond_axis(2, home) && !g.beyond_axis(1, home));
    let id = spawn(&mut g, 1, SWORDSMAN, home);
    let go = |to: Pos| Command::MoveUnits { player: 1, ids: vec![id], to, flags: 0 };
    let from = pos(&g, id);
    // (as if nobody had said anything)
    let mut quiet = g.clone();
    g.step(&[(1, go(away)), (1, Command::Build { player: 1, btype: 47, at: away })]);
    quiet.step(&[]);
    assert_eq!(g.state_hash(), quiet.state_hash(), "the orders do not count");
    // on his own side he goes where he is sent
    let there = near(home, 30).find(|&c| c.dist(home) > 20 && !g.beyond_axis(1, c) && g.world.free(c) && g.tiling().sector(&g.world, c) == g.tiling().sector(&g.world, from)).unwrap();
    g.step(&[(1, go(there))]);
    assert!(until(&mut g, 1500, |g| pos(g, id).dist(there) < 4), "from {from:?} to {there:?}, now {:?}", pos(&g, id));
    while g.peace() {
        g.step(&[]);
    }
    assert!(!g.beyond_axis(1, away));
    let id = spawn(&mut g, 1, SWORDSMAN, there);
    let go = |to: Pos| Command::MoveUnits { player: 1, ids: vec![id], to, flags: 0 };
    let far = pos(&g, id).dist(away);
    g.step(&[(1, go(away))]);
    assert!(until(&mut g, 1500, |g| g.entities.get(id).is_none_or(|e| !e.alive || e.pos.dist(away) + 10 < far)));
}

// ---- the wall ----

/// Until the peace ends everybody stays on their side, and only thieves get over the wall. Then it is as if there had
/// never been one.
#[test]
fn a_wall_that_only_thieves_get_over() {
    let Some(mut g) = game(RUSH, Agreed { peace: 6, wall: wall::TEAMS, ..PEACE }) else { return };
    let (home, away) = (g.players[0].start, g.players[1].start);
    assert!(!g.wall_stands(), "what the map gives them is theirs");
    g.step(&[]);
    assert!(g.wall_stands() && g.beyond_wall(1, away) && g.beyond_wall(2, home) && !g.beyond_wall(1, home));
    let soldier = spawn(&mut g, 1, SWORDSMAN, home);
    let at = g.free_cell_near(home).unwrap();
    let thief = g.spawn_settler(1, THIEF, at).unwrap();
    let field = open_cell(&g, away);
    let sector = |g: &Game, c: Pos| g.tiling().sector(&g.world, c);
    let from = pos(&g, soldier);
    assert!(sector(&g, from) != 0 && sector(&g, from) != sector(&g, field), "no way leads there");
    let told = |g: &Game| g.notices.iter().filter(|n| n.0 == 1).map(|n| n.2).collect::<Vec<_>>();
    g.step(&[(1, Command::MoveUnits { player: 1, ids: vec![soldier], to: field, flags: 0 })]);
    assert!(told(&g).contains(&Notice::Wall), "{:?}", told(&g));
    g.step(&[(1, Command::Build { player: 1, btype: 47, at: field })]);
    assert!(told(&g).contains(&Notice::Wall), "{:?}", told(&g));
    g.step(&[(1, Command::MoveSpecialists { player: 1, ids: vec![thief], to: field })]);
    assert!(!told(&g).contains(&Notice::Wall), "{:?}", told(&g));
    let (mut over, mut heard) = (false, Vec::new());
    while g.peace() {
        g.step(&[]);
        assert!(!g.beyond_wall(1, pos(&g, soldier)), "a soldier is over it at {}", g.tick);
        over |= g.entities.get(thief).is_some_and(|e| e.alive && g.beyond_wall(1, e.pos));
        heard.extend(told(&g).into_iter().filter(|n| matches!(n, Notice::PeaceSoon | Notice::PeaceEnds | Notice::PeaceOver | Notice::ArmsFree)).map(|n| (g.tick, n)));
    }
    assert!(over, "the thief is at {:?}", g.entities.get(thief).map(|e| e.pos));
    let minute = 60 * TICKS_PER_SECOND;
    assert_eq!(heard, [(minute, Notice::PeaceSoon), (5 * minute, Notice::PeaceEnds), (6 * minute, Notice::PeaceOver)]);
    assert!(!g.wall_stands() && !g.beyond_wall(1, away));
    let new = wusel_game::tiling::Tiling::new(&g.world);
    assert!(g.tiling.as_ref().is_some_and(|t| t.tile_of == new.tile_of), "the land is whole again");
    assert_eq!(sector(&g, from), sector(&g, field));
}

/// Land is taken up to the wall, and no step further.
#[test]
fn towers_take_land_up_to_the_wall() {
    let Some(mut walled) = game(RUSH, Agreed { wall: wall::TEAMS, ..PEACE }) else { return };
    let mut open = game(RUSH, PEACE).unwrap();
    walled.step(&[]);
    open.step(&[]);
    let (w, side) = (walled.world.clone(), walled.world.side.clone());
    let own = side[w.idx(walled.players[0].start)];
    // (all of his side is his)
    for g in [&mut walled, &mut open] {
        for i in 0..w.cells() {
            if side[i] == own && g.world.owner[i] == 0 {
                g.world.owner[i] = 1;
            }
        }
    }
    let at_wall = |c: Pos| side[w.idx(c)] == own && near(c, 6).any(|n| w.inside(n) && side[w.idx(n)] == 0);
    let at = (0..w.cells()).map(|i| w.pos(i)).find(|&c| at_wall(c) && walled.check_build(1, 47, c).is_some() && open.check_build(1, 47, c).is_some());
    let at = at.expect("a site at the wall");
    let beyond = |g: &Game| (0..w.cells()).filter(|&i| g.world.owner[i] == 1 && side[i] != own).count() as i32;
    let [with, without] = [walled, open].map(|mut g| {
        let before = beyond(&g);
        let id = g.place_finished_building(1, 47, at).expect("a tower");
        assert!(g.ensure_tower(id), "it is a tower");
        g.add_soldier_to_start_tower(id, SWORDSMAN);
        run(&mut g, 60);
        beyond(&g) - before
    });
    assert!(with == 0 && without > 20, "{with} cells beyond it, without a wall {without}");
}

/// Everybody has an area of his own, also who plays alone, and in a peace without an end. Between teams there is nothing
/// to keep apart then.
#[test]
fn an_own_area_without_opponents() {
    for (wall, peace, stands) in [(wall::OWN, u16::MAX, true), (wall::OWN, 2, true), (wall::OWN, 0, false), (wall::TEAMS, 2, false), (wall::OFF, 2, false)] {
        let Some(mut g) = free_game(&[0], &[1], 1, Agreed { peace, wall, ..Agreed::default() }) else { return };
        run(&mut g, 20);
        assert_eq!(g.wall_stands(), stands, "{wall} with {peace} minutes");
        if stands {
            let own = g.world.side[g.world.idx(g.players[0].start)];
            let cells = g.world.side.iter().filter(|s| **s == own).count();
            assert!(own != 0 && (g.world.cells() / 50..g.world.cells() * 2 / 3).contains(&cells), "{cells} of {}", g.world.cells());
        }
    }
    let Some(mut g) = free_game(&[0, 1], &[1, 2], 1, Agreed { peace: u16::MAX, wall: wall::TEAMS, ..Agreed::default() }) else { return };
    run(&mut g, 20);
    assert!(!g.wall_stands(), "a wall for ever");
}

/// War machines wait longer than soldiers, if that was agreed.
#[test]
fn war_machines_wait_longer() {
    let Some(mut g) = game("Map/Campaign/roman01.map", Agreed { peace: 1, later: 1, ..PEACE }) else { return };
    g.ensure_water();
    let fits = |g: &Game, c: Pos| g.wheeler_fits(c, 0) && g.wheeler_passable(c);
    // far from everybody
    let armed: Vec<Pos> = g.mil.units.keys().chain(g.mil.towers.keys()).filter_map(|&id| g.entities.get(id)).map(|e| e.pos).collect();
    let beside = |g: &Game, c: Pos| near(c, 9).find(|&n| n.dist(c) >= 6 && g.world.inside(n) && fits(g, n));
    let quiet = |c: Pos| armed.iter().all(|a| a.dist(c) >= 35) && fits(&g, c) && beside(&g, c).is_some();
    let cell = (0..g.world.cells()).step_by(5).map(|i| g.world.pos(i)).find(|&c| !g.world.near_edge(c, 20) && quiet(c)).expect("a quiet place");
    let place = beside(&g, cell).unwrap();
    let machine = g.add_vehicle(1, vt::WARMACHINE, cell, -1).unwrap();
    let other = g.add_vehicle(2, vt::WARMACHINE, place, -1).unwrap();
    g.entities.vehicle_mut(machine).unwrap().ammo = 32;
    let (end, arms) = (60 * TICKS_PER_SECOND, 120 * TICKS_PER_SECOND);
    assert_eq!((g.peace_ends(), g.arms_from()), (end, arms));
    let before = health(&g);
    let mut free = Vec::new();
    while g.arms_wait() {
        let orders = if g.tick == end + 10 { vec![(1, Command::VehicleAttack { player: 1, ids: vec![machine], at: place })] } else { Vec::new() };
        g.step(&orders);
        free.extend(g.notices.iter().filter(|n| n.0 == 1 && n.2 == Notice::ArmsFree).map(|_| g.tick));
        assert!(!hurt(&before, &g, &[machine, other]) && g.shots_left(machine) == 32, "a shot at {}", g.tick);
    }
    assert_eq!(free, [arms]);
    assert!(until(&mut g, 3000, |g| hurt(&before, g, &[other])), "it shoots afterwards");
}

// ---- the economy ----

/// Ore under a mine: what a mine brings in for so many meals.
fn mined(mines: u8, ore: u8) -> Option<(u32, u32, u32)> {
    let mut g = game("Map/Campaign/roman01.map", Agreed { mines, ..Agreed::default() })?;
    let names = rules();
    let btype = names.names().g("BUILDING_COALMINE") as u16;
    // (a mountain of our own)
    let at = open_cell(&g, g.players[0].start);
    for c in near(at, 9) {
        let i = g.world.idx(c);
        g.world.resource[i] = if c.dist(at) < 6 { 0x10 | ore } else { 0 };
    }
    let mine = g.place_finished_building(1, btype, at)?;
    let kind = near(at, 9).map(|c| g.world.resource[g.world.idx(c)]).max().unwrap() >> 4;
    assert_eq!(kind, 1, "coal");
    let left = |g: &Game| -> u32 { near(at, 9).map(|c| u32::from(g.world.resource[g.world.idx(c)] & 15)).sum() };
    let before = left(&g);
    // (the first miners do not need a meal)
    let (mut found, mut shifts, mut last) = (0, 0, g.entities.building(mine).unwrap().credits);
    let piles = g.entities.building(mine).unwrap().piles.clone();
    for _ in 0..12_000 {
        for &p in &piles {
            let p = g.entities.pile_mut(p).unwrap();
            p.amount = if p.role == PileRole::Deliver { 8 } else { 0 };
        }
        g.step(&[]);
        let b = g.entities.building(mine).unwrap();
        // (one more shift was decided when the meals went down)
        if b.credits != last {
            shifts += 1;
            found += u32::from(b.history & 1);
            last = b.credits;
        }
    }
    Some((shifts, found, before - left(&g)))
}

#[test]
fn mines_that_never_fail_or_never_end() {
    let Some((shifts, found, used)) = mined(0, 3) else { return };
    let (s1, f1, u1) = mined(1, 3).unwrap();
    let (s2, f2, u2) = mined(2, 3).unwrap();
    let (s3, f3, u3) = mined(3, 3).unwrap();
    eprintln!("shifts, finds, ore used: original {shifts} {found} {used}; surely {s1} {f1} {u1}; endless {s2} {f2} {u2}; both {s3} {f3} {u3}");
    assert!(shifts > 10 && found < shifts, "poor ore fails sometimes");
    assert!(f1 == s1 && u1 > 0);
    assert!(f2 < s2 && u2 == 0);
    assert!(f3 == s3 && u3 == 0);
}

/// Nothing to level: the ground stays, and the house stands sooner.
#[test]
fn the_ground_stays_as_it_is() {
    let Some(mut g) = game("Map/Campaign/roman01.map", Agreed::default()) else { return };
    let start = g.players[0].start;
    let slope = near(start, 45).find(|&c| g.world.inside(c) && g.check_build(1, 1, c).is_some_and(|b| !b.dig.is_empty())).expect("a slope");
    g.tweaks.agreed.ground = 1;
    assert!(g.check_build(1, 1, slope).is_some_and(|b| b.dig.is_empty()));
    let heights = g.world.height.clone();
    g.step(&[(1, Command::Build { player: 1, btype: 1, at: slope })]);
    run(&mut g, 4000);
    assert!(g.world.height == heights);
    let house = g.entities.iter().any(|e| e.alive && e.owner == 1 && e.pos.dist(slope) < 3 && matches!(&e.kind, Kind::Building(b) if b.btype == 1));
    assert!(house);
}

// ---- allies ----

#[test]
fn allies_share_their_ferries() {
    let aboard = |shared: bool, number: i32, alliance: u8| -> Option<u8> {
        let mut g = game("Map/Campaign/roman01.map", Agreed { allied_ferries: shared, ..Agreed::default() })?;
        let changes = wusel_stats::Changes([("ferry.allies".to_owned(), number)].into());
        g.rules = g.rules.take().map(|r| std::sync::Arc::new(r.with_changes(&changes)));
        g.mil.players[1].alliance = alliance;
        g.ensure_water();
        let start = g.players[0].start;
        let home = g.tiling().sector(&g.world, start);
        let shore = |g: &Game, f: Pos| near(f, 5).find(|&c| g.world.inside(c) && !g.world.blocked(c) && !g.is_water(c) && g.tiling().sector(&g.world, c) == home);
        let landing = near(start, 70).find(|&f| g.world.inside(f) && g.ship_nav(f) != 0 && shore(&g, f).is_some())?;
        let ferry = g.add_vehicle(2, vt::FERRY, landing, -1).unwrap();
        let at = shore(&g, landing).unwrap();
        let ids: Vec<Id> = (0..3).map(|_| spawn(&mut g, 1, SWORDSMAN, at)).collect();
        g.step(&[(1, Command::BoardFerry { player: 1, ferry, ids: ids.clone() })]);
        until(&mut g, 1500, |g| g.ferry_load(ferry) == 3);
        let load = g.ferry_load(ferry);
        if load == 3 {
            // the owner lets them out, and they are still their player's
            g.step(&[(2, Command::UnloadFerry { id: ferry })]);
            assert!(g.ferry_load(ferry) == 0 && ids.iter().all(|&id| g.entities.get(id).is_some_and(|e| e.alive && e.owner == 1)));
        }
        Some(load)
    };
    let Some(shared) = aboard(true, 0, 1) else { return };
    assert_eq!(shared, 3);
    assert_eq!(aboard(false, 0, 1), Some(0), "as the original");
    assert_eq!(aboard(true, 0, 2), Some(0), "not those of an enemy");
    // a balance may have it as well
    assert_eq!((aboard(false, 1, 1), aboard(false, 1, 2)), (Some(3), Some(0)));
}

/// The leader's bonus: those who join him later have it only if it was agreed.
#[test]
fn a_leader_helps_who_comes_later() {
    let squad = |all: bool| -> Option<Vec<bool>> {
        let mut g = game(ISSOS, Agreed { leader_for_all: all, ..Agreed::default() })?;
        let at = open_cell(&g, g.players[0].start);
        let first = spawn(&mut g, 1, SWORDSMAN, at);
        let leader = spawn(&mut g, 1, SQUAD_LEADER, at);
        let later = spawn(&mut g, 1, SWORDSMAN, at);
        g.step(&[(1, Command::SetGroup { player: 1, group: 1, ids: vec![first, leader, later] })]);
        Some([first, later].iter().map(|&id| g.unit(id).unwrap().squad).collect())
    };
    let Some(original) = squad(false) else { return };
    assert_eq!((original, squad(true)), (vec![true, false], Some(vec![true, true])));
}

// ---- giving up ----

fn own(g: &Game, player: u8) -> (usize, usize, usize) {
    let of = |f: &dyn Fn(&Kind) -> bool| g.entities.iter().filter(|e| e.alive && e.owner == player && f(&e.kind)).count();
    let land = g.world.owner.iter().filter(|&&o| o == player).count();
    (of(&|k| matches!(k, Kind::Building(_))), of(&|k| matches!(k, Kind::Settler(_) | Kind::Vehicle(_))), land)
}

fn give_up(tribes: &[u8], given_up: u8) -> Option<(Game, (usize, usize, usize), (usize, usize, usize))> {
    let mut g = free_game(tribes, &[1, 1, 2], 1, Agreed { given_up, ..Agreed::default() })?;
    run(&mut g, 300);
    let at = open_cell(&g, g.players[0].start);
    for _ in 0..5 {
        spawn(&mut g, 1, SWORDSMAN, at);
    }
    let (before, ally) = (own(&g, 1), own(&g, 2));
    g.script.outbox.clear();
    g.step(&[(1, Command::GiveUp { player: 1 })]);
    assert!(g.gave_up(1) && g.defeated(1) && !g.defeated(2) && !g.defeated(3));
    assert!(g.script.outbox.iter().any(|o| matches!(o, ScriptOutput::PlayerLost(1))), "everybody is told");
    assert!(g.mil.winner.is_none(), "the others play on");
    run(&mut g, 1500);
    Some((g, before, ally))
}

#[test]
fn whoever_gives_up_leaves_what_was_agreed() {
    for tribes in [[0u8, 1, 2], [4, 0, 1], [3, 0, 1]] {
        let Some((mut g, before, _)) = give_up(&tribes, 0) else { return };
        let after = own(&g, 1);
        eprintln!("{tribes:?}: houses, people, land {before:?}; stays {after:?}");
        assert!(after.0 > 0 && after.2 > before.2 / 2, "it all stays");
        // nobody listens to him any more
        let soldier = g.entities.iter().find(|e| e.alive && e.owner == 1 && g.unit(e.id).is_some_and(|u| !u.inside)).map(|e| (e.id, e.pos));
        if let Some((id, at)) = soldier {
            let to = open_cell(&g, at.offset(20, 0));
            g.step(&[(1, Command::MoveUnits { player: 1, ids: vec![id], to, flags: 0 })]);
            assert!(g.unit(id).is_none_or(|u| u.dest != Some(to)));
        }

        let (g, _, _) = give_up(&tribes, 1).unwrap();
        assert_eq!(own(&g, 1), (0, 0, 0), "{tribes:?}: everything is gone");

        let (g, before, ally) = give_up(&tribes, 2).unwrap();
        let heir = own(&g, 2);
        eprintln!("{tribes:?}: {before:?} to an ally with {ally:?}: {heir:?}");
        assert_eq!(own(&g, 1), (0, 0, 0));
        assert!(heir.2 > ally.2 + before.2 / 2, "the land goes to the ally");
        assert!(heir.1 >= ally.1 + 5, "and the soldiers");
    }
}

/// Whatever was agreed: whoever gives up for good has no house and no land any more, and his people
/// stay and do nothing, not even fight. A saved match goes on in the same way.
#[test]
fn whoever_falls_leaves_his_people_standing() {
    for (tribes, given_up) in [([0u8, 1, 2], 0), ([4, 0, 1], 2), ([3, 0, 1], TOWN_RESTS)] {
        let Some(mut g) = free_game(&tribes, &[1, 1, 2], 1, Agreed { given_up, ..Agreed::default() }) else { return };
        run(&mut g, 300);
        let at = open_cell(&g, g.players[0].start);
        let to = open_cell(&g, at.offset(20, 0));
        let own_men: Vec<Id> = (0..5).map(|_| spawn(&mut g, 1, SWORDSMAN, at)).collect();
        g.step(&[(1, Command::MoveUnits { player: 1, ids: own_men.clone(), to, flags: 0 })]);
        run(&mut g, 20);
        let others = [own(&g, 2), own(&g, 3)];
        // nobody can do it for him
        g.step(&[(2, Command::Fall { player: 1 }), (3, Command::Vanish { player: 1 })]);
        assert!(!g.defeated(1));
        g.script.outbox.clear();
        g.step(&[(1, Command::Fall { player: 1 })]);
        assert!(g.gave_up(1) && g.defeated(1) && g.stands(1) && !g.defeated(2) && !g.defeated(3));
        assert!(g.script.outbox.iter().any(|o| matches!(o, ScriptOutput::PlayerLost(1))), "everybody is told");
        run(&mut g, 200);
        let after = own(&g, 1);
        assert_eq!((after.0, after.2), (0, 0), "{tribes:?}: no house and no land");
        assert!(after.1 >= 5, "{tribes:?}: the people stay");
        let stand = |g: &Game| own_men.iter().map(|&id| g.entities.get(id).filter(|e| e.alive).map(|e| e.pos)).collect::<Vec<_>>();
        let there = stand(&g);
        // an enemy beside them: they do not even look
        let beside = there[0].unwrap();
        let foe = spawn(&mut g, 3, SWORDSMAN, beside);
        assert!(g.valid_target(1, wusel_game::military::Class::S, foe).is_none());
        let health = |g: &Game| own_men.iter().map(|&id| g.entities.get(id).filter(|e| e.alive).map_or(0, |e| e.health)).sum::<i32>();
        let before = health(&g);
        let mut saved: Game = bincode::deserialize(&bincode::serialize(&g).unwrap()).unwrap();
        saved.rebuild_derived(rules());
        g.step(&[(1, Command::MoveUnits { player: 1, ids: own_men.clone(), to, flags: 0 })]);
        saved.step(&[]);
        run(&mut g, 300);
        run(&mut saved, 300);
        assert_eq!(saved.state_hash(), g.state_hash(), "{tribes:?}");
        let now = stand(&g);
        // (whoever passes pushes them aside, as everybody who stands about)
        assert!(now.iter().zip(&there).all(|(a, b)| a.zip(*b).is_none_or(|(a, b)| a.dist(b) <= 4)), "{tribes:?}: {there:?} {now:?}");
        assert!(health(&g) < before, "{tribes:?}: the enemy gets at them, they do not dodge him for ever");
        assert!(own(&g, 2).0 >= others[0].0 && own(&g, 3).0 >= others[1].0, "the others have what they had");
        // and then nothing is left at all
        g.step(&[(1, Command::Vanish { player: 1 })]);
        run(&mut g, 60);
        assert_eq!(own(&g, 1), (0, 0, 0), "{tribes:?}");
    }
}

/// Also at once, and that is giving up, too.
#[test]
fn whoever_vanishes_has_lost() {
    let Some(mut g) = free_game(&[0, 1, 2], &[1, 1, 2], 1, Agreed::default()) else { return };
    run(&mut g, 300);
    g.step(&[(1, Command::Vanish { player: 1 })]);
    assert!(g.gave_up(1) && g.defeated(1));
    run(&mut g, 60);
    assert_eq!(own(&g, 1), (0, 0, 0));
    assert!(own(&g, 2).0 > 0 && own(&g, 3).0 > 0);
}

// ---- the towns of beaten players ----

fn houses(g: &Game, player: u8) -> Vec<(Id, &Building)> {
    g.entities.iter().filter(|e| e.alive && e.owner == player).filter_map(|e| Some((e.id, g.entities.building(e.id)?))).collect()
}

fn people(g: &Game, player: u8) -> Vec<(Id, &Settler)> {
    g.entities.iter().filter(|e| e.alive && e.owner == player).filter_map(|e| Some((e.id, g.entities.settler(e.id)?))).collect()
}

/// He works, or is on his way to it.
fn at_work(s: &Settler) -> bool {
    matches!(s.activity, Activity::Job(_) | Activity::Convert { .. } | Activity::Dig { .. } | Activity::Build { .. } | Activity::Specialist)
}

/// Goods of a player, wherever they are.
fn goods(g: &Game, player: u8) -> usize {
    let lie = g.entities.iter().filter(|e| e.alive && e.owner == player).filter_map(|e| g.entities.pile(e.id)).map(|p| usize::from(p.amount)).sum::<usize>();
    lie + people(g, player).iter().filter(|(_, s)| s.carrying != 0).count()
}

/// Two towns of computer players in full swing, and somebody without whom the match would be over.
fn towns(given_up: u8) -> Option<Game> {
    let mut g = free_game_of(&[0, 1, 2], &[1, 2, 3], &[2, 2, 1], Agreed { given_up, ..Agreed::default() })?;
    let busy = |g: &Game| {
        let h = houses(g, 1);
        let sites = h.iter().filter(|(_, b)| b.site.is_some()).count();
        let carriers = people(g, 1).iter().filter(|(_, s)| matches!(&s.activity, Activity::Job(run) if run.return_to.is_some())).count();
        sites > 1 && h.len() - sites > 8 && carriers > 2
    };
    run(&mut g, 4000);
    assert!(until(&mut g, 12_000, busy), "the town works");
    Some(g)
}

/// The first player loses, with a soldier and a geologist on their way.
fn beaten(g: &mut Game) -> (Id, Pos, Id) {
    let at = open_cell(g, g.players[0].start);
    let to = open_cell(g, at.offset(14, 0));
    let soldier = spawn(g, 1, SWORDSMAN, at);
    let free = g.free_cell_near(at).expect("free cell");
    let geologist = g.spawn_settler(1, wusel_game::specialists::GEOLOGIST, free).unwrap();
    g.step(&[
        (1, Command::MoveUnits { player: 1, ids: vec![soldier], to, flags: 0 }),
        (1, Command::MoveSpecialists { player: 1, ids: vec![geologist], to }),
        (1, Command::GiveUp { player: 1 }),
    ]);
    assert!(g.defeated(1) && !g.defeated(2) && !g.defeated(3));
    assert_eq!(g.unit(soldier).unwrap().dest, Some(to));
    (soldier, to, geologist)
}

/// Whatever was agreed: the houses of a beaten player are off, and nobody brings them anything.
#[test]
fn the_houses_of_the_beaten_stop() {
    for given_up in [0, TOWN_RESTS] {
        let Some(mut g) = towns(given_up) else { return };
        let on = |g: &Game, p: u8| houses(g, p).iter().map(|(id, b)| (*id, b.working)).collect::<Vec<_>>();
        let mut same = g.clone();
        same.step(&[]);
        let (_, _, geologist) = beaten(&mut g);
        assert_eq!([on(&g, 2), on(&g, 3)], [on(&same, 2), on(&same, 3)], "the others' houses are as they were");
        let still = |g: &Game| houses(g, 1).iter().filter(|(_, b)| b.working && !bt::is_tower(b.btype)).count();
        assert_eq!(still(&g), 0, "no house works");
        for (id, s) in people(&g, 1) {
            let Activity::Job(run) = &s.activity else { continue };
            let Some(pile) = g.entities.pile(run.dest).filter(|p| run.return_to.is_some() && p.role == PileRole::Deliver) else { continue };
            let tower = g.entities.building(pile.building).is_none_or(|b| bt::is_tower(b.btype));
            assert!(tower, "{id} brings something to a house that stands still");
        }
        run(&mut g, 20);
        // in the original the others go on with what they do
        assert_eq!(g.specialist(geologist).is_some(), given_up == 0);
    }
}

/// With the rule everybody lays down the work, and it stays like that; soldiers get to where they
/// were sent. A saved match goes on in the same way.
#[test]
fn the_town_of_the_beaten_rests() {
    let Some(mut g) = towns(TOWN_RESTS) else { return };
    let (soldier, to, geologist) = beaten(&mut g);
    assert!(g.town_rests(1) && !g.town_rests(2));
    run(&mut g, 20);
    assert!(houses(&g, 1).iter().all(|(_, b)| b.site.is_none() || !b.working), "no site is built on");
    // (only workers of houses finish their round)
    let others = people(&g, 1).into_iter().filter(|(_, s)| at_work(s) && !matches!(&s.activity, Activity::Job(run) if run.return_to.is_none())).count();
    assert_eq!(others, 0, "nobody works outside the houses");
    assert!(matches!(g.entities.settler(geologist).unwrap().activity, Activity::Idle));
    let coming = |g: &Game| g.entities.iter().filter(|e| e.alive && e.owner == 1).filter_map(|e| g.entities.pile(e.id)).map(|p| u32::from(p.coming) + u32::from(p.leaving)).sum::<u32>();
    let mut saved: Game = bincode::deserialize(&bincode::serialize(&g).unwrap()).unwrap();
    saved.rebuild_derived(rules());

    run(&mut g, 2000);
    assert!(pos(&g, soldier).dist(to) <= 3, "the soldier is where he was sent");
    assert_eq!(people(&g, 1).iter().filter(|(_, s)| at_work(s)).count(), 0, "every round is over");
    assert_eq!(coming(&g), 0, "nothing is waited for or kept for anybody");
    let state = |g: &Game| (goods(g, 1), people(g, 1).len(), houses(g, 1).iter().map(|(id, b)| (*id, b.site.is_some())).collect::<Vec<_>>());
    let before = state(&g);
    run(&mut g, 1500);
    let after = state(&g);
    assert!(after.0 <= before.0 && after.1 <= before.1, "nothing new: {before:?} {after:?}");
    assert!(after.2.iter().all(|h| before.2.contains(h)), "nothing is built");
    assert!(people(&g, 2).iter().any(|(_, s)| at_work(s)) && houses(&g, 2).iter().any(|(_, b)| b.working), "the other town goes on");
    run(&mut saved, 3500);
    assert_eq!(saved.state_hash(), g.state_hash());
}

/// A town in full swing falls in one step, and then the land is what it is for somebody who loads the
/// match: what hangs together on the map is worked out once for all houses, so nothing of that may be
/// left undone. Nobody is on his way to a house that is no more.
#[test]
fn a_whole_town_falls_at_once() {
    let Some(town) = towns(0) else { return };
    for last in [Command::Fall { player: 1 }, Command::Vanish { player: 1 }] {
        let mut g = town.clone();
        g.step(&[(1, last.clone())]);
        let after = own(&g, 1);
        assert_eq!((after.0, after.2), (0, 0), "{last:?}: no house and no land");
        let new = wusel_game::tiling::Tiling::new(&g.world);
        assert!(g.tiling.as_ref().is_some_and(|t| t.tile_of == new.tile_of), "{last:?}: the land is cut anew");
        for (id, s) in people(&g, 1) {
            assert!(!matches!(&s.activity, Activity::Job(run) if run.return_to.is_some()), "{last:?}: {id} still carries");
        }
        let mut saved: Game = bincode::deserialize(&bincode::serialize(&g).unwrap()).unwrap();
        saved.rebuild_derived(rules());
        run(&mut g, 600);
        run(&mut saved, 600);
        assert_eq!(saved.state_hash(), g.state_hash(), "{last:?}");
    }
}

/// It is the same for whoever loses the last tower.
#[test]
fn without_a_tower_the_town_rests() {
    let Some(mut g) = towns(TOWN_RESTS) else { return };
    for id in houses(&g, 1).into_iter().filter(|(_, b)| bt::is_tower(b.btype)).map(|(id, _)| id).collect::<Vec<_>>() {
        g.demolish(id, false);
    }
    assert!(until(&mut g, 200, |g| g.defeated(1)));
    run(&mut g, 2000);
    assert!(houses(&g, 1).iter().all(|(_, b)| !b.working));
    assert_eq!(people(&g, 1).iter().filter(|(_, s)| at_work(s)).count(), 0);
    assert!(!g.defeated(2) && people(&g, 2).iter().any(|(_, s)| at_work(s)));
}

/// Also after the match was decided: somebody lost and watches how the computers go on.
#[test]
fn a_town_beaten_after_the_decision_rests() {
    for rule in [0, TOWN_RESTS] {
        let Some(mut g) = free_game_of(&[0, 1, 2], &[1, 2, 3], &[1, 2, 2], Agreed { given_up: rule, ..Agreed::default() }) else { return };
        run(&mut g, 200);
        g.step(&[(1, Command::GiveUp { player: 1 })]);
        assert!(until(&mut g, 200, |g| g.mil.winner == Some(0)), "nobody who plays himself is left");
        for id in houses(&g, 2).into_iter().filter(|(_, b)| bt::is_tower(b.btype)).map(|(id, _)| id).collect::<Vec<_>>() {
            g.demolish(id, false);
        }
        run(&mut g, 60);
        assert_eq!((g.defeated(2), g.town_rests(2)), (rule != 0, rule != 0));
        assert!(!g.defeated(3));
    }
}

/// The last side that is left has won.
#[test]
fn the_match_ends_when_one_side_is_left() {
    let Some(mut g) = free_game(&[0, 1, 2], &[1, 1, 2], 1, Agreed::default()) else { return };
    run(&mut g, 100);
    g.step(&[(3, Command::GiveUp { player: 3 })]);
    assert!(until(&mut g, 200, |g| g.mil.winner.is_some()));
    assert_eq!(g.mil.winner, Some(g.alliance(1)));
}

/// Somebody else cannot do it for him.
#[test]
fn only_oneself_can_give_up() {
    let Some(mut g) = free_game(&[0, 1, 2], &[1, 1, 2], 1, Agreed::default()) else { return };
    g.step(&[(2, Command::GiveUp { player: 1 })]);
    assert!(!g.gave_up(1) && !g.defeated(1));
}

#[test]
fn statistics_of_others_are_hidden_until_the_end() {
    let Some(mut g) = free_game(&[0, 1, 2], &[1, 1, 2], 1, Agreed::default()) else { return };
    let seen = |g: &Game| [1u8, 2, 3].map(|p| g.shows_statistics(1, p));
    assert_eq!(seen(&g), [true; 3]);
    g.tweaks.agreed.statistics = 1;
    assert_eq!(seen(&g), [true, true, false]);
    g.tweaks.agreed.statistics = 2;
    assert_eq!(seen(&g), [true, false, false]);
    g.mil.winner = Some(1);
    assert_eq!(seen(&g), [true; 3]);
}

/// Nothing is agreed: these numbers are what every match had before.
#[test]
fn nothing_agreed_is_the_original() {
    assert_eq!(Agreed::default(), Agreed { peace: 0, ..PEACE });
    assert!(bt::is_tower(47));
}
