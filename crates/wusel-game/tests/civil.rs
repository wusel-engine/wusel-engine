//! Animals and hunting, specialists, axe warriors, squad leaders and the
//! non-military spells (animals.rs, specialists.rs, axe.rs, squad.rs,
//! spells.rs) on real maps; they skip silently when the game data is not
//! installed.

use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Activity, Id, Kind, PileRole};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{DIRS, Pos, Spiral};
use std::sync::{Arc, OnceLock};

const ISSOS: &str = "Map/Multiplayer/Issos Brawl.map";
const ROMAN: &str = "Map/Campaign/roman01.map";
const MAYA: &str = "Map/Campaign/maya01.map";
const VIKING: &str = "Map/Campaign/viking01.map";

fn rules() -> Arc<wusel_game::rules::Rules> {
    static R: OnceLock<Arc<wusel_game::rules::Rules>> = OnceLock::new();
    R.get_or_init(|| {
        Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), false).unwrap())
    })
    .clone()
}

fn game(map: &str) -> Option<Game> {
    let d = install::find()?;
    let map = MapFile::open(&d.join(map)).inspect_err(|e| eprintln!("skipped: {map}: {e}")).ok()?;
    let mut g = Game::from_map(&map, rules()).unwrap();
    for (i, mp) in g.mil.players.iter_mut().enumerate() {
        mp.alliance = i as u8 + 1;
    }
    Some(g)
}

fn bt(name: &str) -> u16 {
    rules().names().g(&format!("BUILDING_{name}")) as u16
}

fn gd(name: &str) -> u8 {
    rules().names().g(&format!("GOOD_{name}")) as u8
}

fn run(g: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        g.step(&[]);
    }
}

fn run_until(g: &mut Game, max: u32, mut cond: impl FnMut(&Game) -> bool) -> Option<u32> {
    for t in 0..max {
        g.step(&[]);
        if cond(g) {
            return Some(t + 1);
        }
    }
    None
}

/// Takes the soldiers of `player` off the map: they attack specialists who come near.
fn send_soldiers_away(g: &mut Game, player: u8) {
    let theirs = |g: &Game, id: Id| g.entities.get(id).is_some_and(|e| e.owner == player) && g.on_map(id);
    let ids: Vec<Id> = g.mil.units.keys().copied().filter(|&id| theirs(g, id)).collect();
    ids.into_iter().for_each(|id| g.remove_from_map(id));
}

fn cells_near(p: Pos, r: usize) -> impl Iterator<Item = Pos> {
    Spiral::get()
        .up_to(r)
        .iter()
        .map(move |e| p.offset(e.dx as i32, e.dy as i32))
}

/// Hand out `n` units of `good` as storage piles near the player's start.
fn give(g: &mut Game, player: u8, good: u8, mut n: u32) {
    let start = g.players[player as usize - 1].start;
    let sp = Spiral::get();
    for e in &sp.entries[sp.first(5)..sp.last(25)] {
        if n == 0 {
            return;
        }
        let p = start.offset(e.dx as i32, e.dy as i32);
        let i = g.world.idx(p);
        if g.world.free(p)
            && g.world.pile[i] == 0
            && g.world.deco[i] == 0
            && g.world.flags[i] & 0x7F == 0
            && g.world.owner[i] == player
            && g.eco_of(p) != 0
            && DIRS
                .iter()
                .all(|&(dx, dy)| g.world.pile[g.world.idx(p.offset(dx, dy))] == 0)
        {
            let k = n.min(8);
            g.create_pile(p, good, k as u8, PileRole::Storage, 0);
            n -= k;
        }
    }
}

fn place(g: &mut Game, player: u8, name: &str) -> Id {
    let t = bt(name);
    let start = g.players[player as usize - 1].start;
    let at = cells_near(start, 40)
        .find(|&p| g.check_build(player, t, p).is_some())
        .unwrap_or_else(|| panic!("no site for {name}"));
    g.place_finished_building(player, t, at).unwrap()
}

/// A specialist (or any settler) of `stype` on a free cell near `at`.
fn spawn(g: &mut Game, player: u8, stype: u16, at: Pos) -> Id {
    let p = g.free_cell_near(at).expect("free cell");
    g.spawn_settler(player, stype, p).unwrap()
}

fn unit(g: &mut Game, player: u8, stype: u16, at: Pos) -> Id {
    let id = spawn(g, player, stype, at);
    g.make_unit(id);
    id
}

fn owned_cells(g: &Game, player: u8) -> usize {
    g.world.owner.iter().filter(|&&o| o == player).count()
}

fn signs(g: &Game) -> usize {
    g.world
        .deco
        .iter()
        .filter(|&&d| wusel_game::specialists::is_sign(d))
        .count()
}

// ------------------------------------------------------------- animals

#[test]
fn animals_populate_and_wander() {
    let Some(mut g) = game(ROMAN) else { return };
    run(&mut g, 3000);
    let n = g.animals.count();
    eprintln!("{n} animals");
    assert!(n > 10, "the map gets animals ({n})");
    let before: Vec<(u32, Pos)> = g.animals.iter().map(|(_, a)| (a.uid, a.pos)).collect();
    run(&mut g, 600);
    let still = |&&(uid, pos): &&(u32, Pos)| g.animals.iter().any(|(_, a)| a.uid == uid && a.pos == pos);
    let moved = n - before.iter().filter(still).count();
    assert!(moved > n / 4, "{moved} of {n} animals moved");
    for (_, a) in g.animals.iter() {
        let i = g.world.idx(a.pos);
        assert_eq!(g.world.flags[i] & 0x09, 0, "animal on a blocked cell");
    }
    // huntable and other species, by Animals.cfg
    let huntable = g
        .animals
        .iter()
        .filter(|(_, a)| g.species(a.species).huntable)
        .count();
    assert!(huntable > 0 && huntable < n, "{huntable} huntable of {n}");
    // what is shot comes back: as many as before after a while, behind trees
    for a in &mut g.animals.list {
        *a = None;
    }
    g.rebuild_animal_index();
    run(&mut g, 3000);
    let back = g.animals.count();
    assert!(back > n / 2, "{back} animals again of {n}");
}

#[test]
fn runaway_animals_flee_from_settlers() {
    let Some(mut g) = game(ROMAN) else { return };
    run(&mut g, 1);
    let start = g.players[0].start;
    let c = cells_near(start, 30)
        .find(|&c| {
            cells_near(c, 3).all(|n| g.world.free(n) && g.world.flags[g.world.idx(n)] & 0x7F == 0)
        })
        .unwrap();
    let slot = g.add_animal(9, c).expect("rabbit"); // rabbit: RUNAWAY = 1
    let uid = g.animals.get(slot).unwrap().uid;
    let rabbit = |g: &Game| g.animals.iter().find(|(_, a)| a.uid == uid).map(|(_, a)| a.clone()).unwrap();
    // nobody else is about: soldiers and specialists of the start would frighten it
    let settler = |id: &Id| g.on_map(*id) && g.entities.settler(*id).is_some();
    let all: Vec<Id> = g.entities.ids().into_iter().filter(settler).collect();
    all.into_iter().for_each(|id| g.remove_from_map(id));
    // carriers do not frighten it
    let carrier = spawn(&mut g, 1, 1, c.offset(3, 0));
    for _ in 0..100 {
        run(&mut g, 1);
        assert!(!matches!(rabbit(&g).state, wusel_game::animals::AState::Flee { .. }));
    }
    g.remove_from_map(carrier);
    // a soldier does, already from some way off
    let at = rabbit(&g).pos;
    unit(&mut g, 1, 29, at.offset(5, 0));
    let fled = run_until(&mut g, 60, |g| matches!(rabbit(g).state, wusel_game::animals::AState::Flee { .. }));
    assert!(fled.is_some(), "it runs");
    // (trees in its way may turn it back for a moment)
    let away = run_until(&mut g, 200, |g| rabbit(g).pos.dist(at) >= 3);
    assert!(away.is_some(), "rabbit ran away: {at:?} → {:?}", rabbit(&g).pos);
}

/// Where nothing lives, the hunter says so, and only once.
#[test]
fn hunter_says_that_there_are_no_animals() {
    let Some(mut g) = game(ROMAN) else { return };
    run(&mut g, 1);
    let empty = |g: &mut Game| {
        if g.animals.iter().next().is_some() {
            g.animals.list.iter_mut().for_each(|a| *a = None);
            g.rebuild_animal_index();
        }
    };
    empty(&mut g);
    let hut = place(&mut g, 1, "HUNTERHUT");
    give(&mut g, 1, gd("BOW"), 1);
    let mut said = 0;
    for _ in 0..12_000 {
        g.step(&[]);
        empty(&mut g);
        said += g.notices.iter().filter(|n| n.2 == wusel_game::notices::Notice::NoAnimals).count();
    }
    let worker = g.entities.building(hut).unwrap().worker;
    assert!(worker != 0, "the hut has its hunter");
    assert_eq!(said, 1);
}

#[test]
fn hunter_shoots_and_brings_meat() {
    let Some(mut g) = game(ROMAN) else { return };
    run(&mut g, 1);
    let hut = place(&mut g, 1, "HUNTERHUT");
    give(&mut g, 1, gd("BOW"), 1);
    let (at, wc) = (
        g.entities.get(hut).unwrap().pos,
        g.entities.building(hut).unwrap().work_center,
    );
    let center = at.offset(wc.0, wc.1);
    let eco = g.entity_eco(hut);
    let mut added = 0;
    for c in cells_near(center, 8) {
        if added < 4 && g.eco_of(c) == eco && g.add_animal(4, c).is_some() {
            added += 1; // deer (huntable)
        }
    }
    assert!(added > 0);
    // he shoots from some way off
    let dead = |g: &Game| {
        let shot = |a: &&wusel_game::animals::Animal| matches!(a.state, wusel_game::animals::AState::Dead { .. });
        g.animals.iter().map(|(_, a)| a).find(shot).map(|a| a.pos)
    };
    if run_until(&mut g, 4000, |g| dead(g).is_some()).is_some() {
        let (w, prey) = (g.entities.building(hut).unwrap().worker, dead(&g).unwrap());
        let far = g.entities.get(w).unwrap().pos.dist(prey);
        assert!(far < 12, "{far} cells away");
    }
    let meat = gd("MEAT");
    let t = run_until(&mut g, 8000, |g| g.players[0].produced[meat as usize] >= 2);
    eprintln!("2 meat after {t:?}");
    assert!(t.is_some(), "the hunter brings meat");
    // the meat lies in the hut's output pile (or was carried away)
    let w = g.entities.building(hut).unwrap().worker;
    assert!(g.entities.settler(w).is_some_and(|s| s.stype == 11));
}

/// Two hunters never go for the same animal, and one nobody comes for any more is free again.
#[test]
fn hunters_do_not_share_an_animal() {
    use wusel_game::animals::AState;
    let Some(mut g) = game(ROMAN) else { return };
    run(&mut g, 1);
    let huts = [place(&mut g, 1, "HUNTERHUT"), place(&mut g, 1, "HUNTERHUT")];
    give(&mut g, 1, gd("BOW"), 2);
    let mut there = [false; 2];
    let came = run_until(&mut g, 8000, |g| {
        for (t, &h) in there.iter_mut().zip(&huts) {
            *t |= g.entities.building(h).unwrap().worker_inside;
        }
        there == [true; 2]
    });
    assert!(came.is_some(), "a hunter in each hut");
    let add = |g: &mut Game| -> usize {
        let mut added = 0;
        for hut in huts {
            let (at, wc) = (g.entities.get(hut).unwrap().pos, g.entities.building(hut).unwrap().work_center);
            let eco = g.entity_eco(hut);
            let cells = cells_near(at.offset(wc.0, wc.1), 12).filter(|&c| g.eco_of(c) == eco).collect::<Vec<_>>();
            added += cells.into_iter().step_by(5).filter(|&c| g.add_animal(4, c).is_some()).take(8).count();
        }
        added
    };
    let reserved = |g: &Game| -> Vec<(Id, Pos)> {
        let alive = g.animals.iter().map(|(_, a)| a).filter(|a| a.hunter != 0 && !matches!(a.state, AState::Dead { .. }));
        alive.map(|a| (a.hunter, a.pos)).collect()
    };
    let target = |g: &Game, hut: Id| match &g.entities.settler(g.entities.building(hut)?.worker)?.activity {
        Activity::Job(r) => r.target,
        _ => None,
    };
    // (they run away or are shot: there are always new ones, until both hunters are out)
    let mut both = None;
    for round in 0..8 {
        let added = add(&mut g);
        assert!(round > 0 || added >= 8, "{added} animals");
        both = run_until(&mut g, 1000, |g| {
            let r = reserved(g);
            assert!(r.len() < 2 || r[0].0 != r[1].0, "one animal for each hunter: {r:?}");
            huts.iter().all(|&h| target(g, h).is_some_and(|t| r.iter().any(|x| x.1 == t)))
        });
        eprintln!("round {round}: {added} animals, both hunt after {both:?}");
        if both.is_some() {
            break;
        }
    }
    assert!(both.is_some(), "both hunt at the same time: {:?}, {:?}", reserved(&g), huts.map(|h| target(&g, h)));
    assert_ne!(target(&g, huts[0]), target(&g, huts[1]));
    let gone = g.entities.building(huts[0]).unwrap().worker;
    g.step(&[(1, Command::Demolish { id: huts[0] })]);
    let free = run_until(&mut g, 100, |g| reserved(g).iter().all(|x| x.0 != gone));
    assert!(free.is_some(), "his animal is free again");
}

#[test]
fn fish_migration_keeps_the_total() {
    let Some(mut g) = game(ROMAN) else { return };
    // no fishers at work
    for id in g.entities.ids() {
        if let Some(b) = g.entities.building_mut(id) {
            b.working = false;
        }
    }
    let fish = |g: &Game| -> u32 {
        g.world
            .resource
            .iter()
            .zip(&g.world.ground)
            .filter(|(r, gr)| *r >> 4 == 0 && (*gr >> 4 == 0 || *gr >> 4 == 6))
            .map(|(r, _)| (r & 15) as u32)
            .sum()
    };
    let before = fish(&g);
    let cells: Vec<u8> = g.world.resource.to_vec();
    run(&mut g, 2100);
    assert_eq!(fish(&g), before, "fish only migrate");
    let changed = cells
        .iter()
        .zip(&g.world.resource)
        .filter(|(a, b)| a != b)
        .count();
    eprintln!("total fish {before}, {changed} cells changed");
    if before > 0 {
        assert!(changed > 0, "some fish moved");
    }
}

#[test]
fn fish_move_by_chance_and_stay_in_the_sea() {
    let Some(mut g) = game(ROMAN) else { return };
    let all = |g: &Game, c: Pos, is: &dyn Fn(u8) -> bool| DIRS.iter().all(|&(x, y)| g.world.inside(c.offset(x, y)) && is(g.world.ground[g.world.idx(c.offset(x, y))]));
    let at = (0..g.world.cells() as usize).map(|i| g.world.pos(i)).find(|&c| g.world.ground[g.world.idx(c)] < 8 && all(&g, c, &|g| g < 8)).expect("sea");
    let around: Vec<usize> = DIRS.iter().map(|&(x, y)| g.world.idx(at.offset(x, y))).collect();
    let middle = g.world.idx(at);
    // (always the same tick: only chance tells where one goes)
    let goes = |g: &mut Game, there: u8| {
        around.iter().for_each(|&i| g.world.resource[i] = there);
        g.world.resource[middle] = 5;
        g.migrate_fish(middle);
        assert_eq!(around.iter().chain([&middle]).map(|&i| u32::from(g.world.resource[i])).sum::<u32>(), 5 + 6 * u32::from(there));
        around.iter().position(|&i| g.world.resource[i] != there)
    };
    let seen: std::collections::BTreeSet<_> = (0..200).map(|_| goes(&mut g, 1)).collect();
    assert_eq!(seen, (0..6).map(Some).collect(), "to every side");
    // nobody goes where no fish are, nor where there is no room
    assert!((0..50).all(|_| goes(&mut g, 0).is_none()));
    assert!((0..50).all(|_| goes(&mut g, 15).is_none()));
    // nor up a river
    let river = around[0];
    g.world.ground[river] = 0x60;
    assert!((0..200).all(|_| goes(&mut g, 1) != Some(0)));
}

// ------------------------------------------------------------- specialists

/// While he works (movements that begin with `trade`, walking apart), he looks to `side`.
fn faces_his_work(g: &Game, id: Id, trade: &str, side: u8) {
    use wusel_formats::defines::{SETTLER_JOB_PARTS_ANIMATIONS, name};
    let s = g.entities.settler(id).unwrap();
    let part = name(SETTLER_JOB_PARTS_ANIMATIONS, s.anim.into()).unwrap_or_default();
    if part.starts_with(trade) && !part.contains("WALK") {
        assert_eq!(s.dir, side, "{part} at tick {}", g.tick);
    }
}

#[test]
fn geologist_marks_resources() {
    let Some(mut g) = game(VIKING) else { return };
    // as in the original, close together, far apart: cells from one sign to the next
    for (room, apart) in [(0, 2), (1, 1), (2, 4)] {
        g.tweaks.sign_room = room;
        geologist_at_work(g.clone(), None, apart);
    }
    // one who is told otherwise; in the original's rules nobody can be told
    for (all, told, apart) in [(1, 2, 4), (2, 1, 1), (0, 1, 2)] {
        g.tweaks.sign_room = all;
        geologist_at_work(g.clone(), Some(told), apart);
    }
}

fn geologist_at_work(mut g: Game, told: Option<u8>, apart: i32) {
    let start = g.players[0].start;
    let sector = g.tiling().sector(&g.world, start);
    // a reachable mountain cell with room for a sign
    let bare = |c: Pos| {
        g.world.inside(c)
            && g.world.ground[g.world.idx(c)] >> 4 == 2
            && g.world.flags[g.world.idx(c)] == 0
            && cells_near(c, 1).all(|n| g.world.deco[g.world.idx(n)] == 0 && g.world.pile[g.world.idx(n)] == 0)
    };
    let Some(m) = cells_near(start, 45).find(|&c| {
        bare(c)
            && bare(c.offset(0, -1))
            && bare(c.offset(0, 1))
            && g.tiling().sector(&g.world, c) == sector
    }) else {
        return;
    };
    let geo = spawn(&mut g, 1, wusel_game::specialists::GEOLOGIST, start);
    let before = signs(&g);
    let (player, ids, to) = (1, vec![geo], m);
    let order = match told {
        Some(room) => Command::Probe { player, ids, to, room },
        None => Command::MoveSpecialists { player, ids, to },
    };
    g.step(&[(1, order)]);
    assert!(g.specialist(geo).is_some());
    // he goes on until there is no room for another sign, which takes hours on a large mountain
    let count = |g: &Game| signs(g) - before;
    let t = run_until(&mut g, 60_000, |g| {
        faces_his_work(g, geo, "G_", 5);
        count(g) >= 40 || matches!(g.entities.settler(geo).unwrap().activity, Activity::Idle)
    });
    let placed = count(&g);
    eprintln!("{placed} signs after {t:?}");
    assert!(t.is_some(), "the geologist works");
    assert!(placed >= 4, "{placed} signs");
    // a sign shows what lies under itself, and there is as much room between two of them as agreed
    let sign = |c: Pos| g.world.inside(c) && wusel_game::specialists::is_sign(g.world.deco[g.world.idx(c)]);
    // (by the option the first one is where he was sent to)
    assert!(g.tweaks.sign_room == 0 || sign(m), "the first sign");
    let all: Vec<Pos> = cells_near(m, 40).filter(|&s| sign(s)).collect();
    for &s in &all {
        assert_eq!(
            g.world.deco[g.world.idx(s)],
            wusel_game::specialists::sign_for(g.world.resource[g.world.idx(s)])
        );
    }
    let nearest = all.iter().flat_map(|a| all.iter().filter(move |b| *b != a).map(|b| a.dist(*b))).min();
    assert_eq!(nearest, Some(apart));
}

/// On bare rock his signs stand where the original's geologist puts them (seen there, a man sent
/// to the middle of a rock).
#[test]
fn geologist_goes_on_as_in_the_original() {
    let Some(mut g) = game(VIKING) else { return };
    let start = g.players[0].start;
    let sector = g.tiling().sector(&g.world, start);
    let clear = |c: Pos| {
        let w = &g.world;
        w.inside(c) && w.flags[w.idx(c)] == 0 && w.deco[w.idx(c)] == 0 && w.pile[w.idx(c)] == 0 && w.map_obj[w.idx(c)] == 0 && g.tiling().sector(w, c) == sector
    };
    let Some(m) = cells_near(start, 60).find(|&c| cells_near(c, 8).all(clear)) else {
        panic!("no meadow for the rock")
    };
    for c in cells_near(m, 8) {
        let i = g.world.idx(c);
        g.world.ground[i] = 32;
    }
    let geo = spawn(&mut g, 1, wusel_game::specialists::GEOLOGIST, m.offset(-6, 0));
    g.step(&[(1, Command::MoveSpecialists { player: 1, ids: vec![geo], to: m })]);
    let mut seen = Vec::new();
    run_until(&mut g, 3000, |g| {
        let new = |c: &Pos| wusel_game::specialists::is_sign(g.world.deco[g.world.idx(*c)]) && !seen.contains(&(c.x - m.x, c.y - m.y));
        let new: Vec<_> = cells_near(m, 8).filter(new).map(|c| (c.x - m.x, c.y - m.y)).collect();
        seen.extend(new);
        seen.len() >= 8
    });
    assert_eq!(seen, [(1, -1), (0, 0), (-2, -1), (-1, 1), (1, 2), (3, 2), (5, 3), (4, 4)]);
}

#[test]
fn signs_fade_with_the_world_cursor() {
    let Some(mut g) = game(ROMAN) else { return };
    let start = g.players[0].start;
    let mut placed = 0;
    for c in cells_near(start, 20) {
        let s = c.offset(0, -1);
        let i = g.world.idx(s);
        if g.world.deco[i] == 0 && g.world.pile[i] == 0 && g.world.flags[i] & 0x09 == 0 {
            g.place_sign(c);
            placed += 1;
        }
    }
    assert_eq!(signs(&g), placed);
    // with the rule for it they all stay
    let mut stay = g.clone();
    stay.tweaks.signs_stay = true;
    run(&mut stay, 20_000);
    assert_eq!(signs(&stay), placed);
    // 7 % per 2000-tick visit: about half are gone after 10 visits
    run(&mut g, 20_000);
    let left = signs(&g);
    eprintln!("{left} of {placed} signs left");
    assert!(left < placed && left > placed / 4, "{left} of {placed}");
}

/// An own cell with a neutral land neighbour near the player's start.
fn border_cell(g: &Game, player: u8) -> Option<Pos> {
    let start = g.players[player as usize - 1].start;
    let sector = g.tiling().sector(&g.world, start);
    cells_near(start, 70).find(|&c| {
        g.world.inside(c)
            && g.world.owner_at(c) == player
            && !g.world.blocked(c)
            && g.tiling().sector(&g.world, c) == sector
            && DIRS.iter().any(|&(dx, dy)| {
                let n = c.offset(dx, dy);
                g.world.inside(n) && g.world.owner_at(n) == 0 && !g.world.blocked(n)
            })
    })
}

/// How long a carrier takes for a field depends on the ground he leaves, not on the one he enters.
#[test]
fn carriers_are_fast_where_they_leave_a_path() {
    use wusel_game::world::cost;
    let Some(mut g) = game(ROMAN) else { return };
    let start = g.players[0].start;
    // a straight line of open ground
    let open = |g: &Game, c: Pos| g.world.inside(c) && g.world.free(c) && g.world.ground[g.world.idx(c)] >> 4 == 1;
    let line = |from: Pos| (0..10).map(move |k| from.offset(k, 0));
    let from = cells_near(start, 40).find(|&c| line(c).all(|p| cells_near(p, 1).all(|n| open(&g, n)))).expect("open ground");
    for p in line(from) {
        for n in cells_near(p, 1) {
            g.world.set_move_class(n, cost::NORMAL);
        }
    }
    // paved in the middle of it
    let paved = |c: Pos| (3..6).contains(&(c.x - from.x));
    for p in line(from).filter(|&p| paved(p)) {
        for n in cells_near(p, 1).filter(|&n| paved(n)) {
            g.world.set_move_class(n, cost::PAVED);
        }
    }
    let id = g.spawn_settler(1, 1, from).unwrap();
    g.step(&[(1, Command::Move { id, to: from.offset(9, 0) })]);
    let mut seen = [0; 2];
    let mut last = None;
    for _ in 0..200 {
        let s = g.entities.settler(id).unwrap();
        if s.step_ticks != 0 && last != Some(s.step_start) {
            last = Some(s.step_start);
            let class = g.world.move_class(s.from);
            // (his own steps wear the grass: a trodden path is quicker, too)
            let ticks = if class == cost::PAVED { 7 } else if class == cost::DUSTY { 8 } else { 9 };
            assert_eq!(s.step_ticks, ticks, "from {:?}, class {class}", s.from);
            seen[usize::from(class == cost::PAVED)] += 1;
        }
        g.step(&[]);
    }
    assert!(seen[0] >= 4 && seen[1] >= 2, "{seen:?} steps on grass and on the road");
}

#[test]
fn pioneer_claims_neutral_land() {
    let Some(mut g) = game(ROMAN) else { return };
    let Some(b) = border_cell(&g, 1) else {
        return;
    };
    let p = spawn(&mut g, 1, wusel_game::specialists::PIONEER, b);
    let before = owned_cells(&g, 1);
    g.apply(1, &Command::Move { id: p, to: b });
    for _ in 0..1500 {
        run(&mut g, 1);
        faces_his_work(&g, p, "P_", 2);
    }
    let gained = owned_cells(&g, 1) - before;
    eprintln!("pioneer claimed {gained} cells");
    assert!(gained >= 5, "{gained} cells claimed");
}

/// A match on the first map that has this: nobody's land, 9 fields to each side, without water,
/// all of whose open fields can be walked to, with rocks and trees in the middle that end there.
fn among_rocks() -> Option<(Game, Pos)> {
    use wusel_game::world::ground::is_water;
    let mut maps: Vec<_> = std::fs::read_dir(install::find()?.join("Map/Multiplayer")).ok()?.flatten().map(|e| format!("Map/Multiplayer/{}", e.file_name().to_string_lossy())).filter(|m| m.ends_with(".map")).collect();
    maps.sort_by_key(|m| (!m.contains("Rush"), m.clone()));
    maps.iter().filter_map(|m| game(m)).find_map(|g| {
        let w = &g.world;
        let rocks = |at: Pos| {
            let sector = g.tiling().sector(w, at);
            let fits = |c: Pos| w.inside(c) && !w.near_edge(c, 3) && w.owner_at(c) == 0 && !is_water(w.ground[w.idx(c)]) && (w.blocked(c) || g.tiling().sector(w, c) == sector);
            if !cells_near(at, 9).all(fits) {
                return None;
            }
            let mut all: Vec<Pos> = cells_near(at, 5).filter(|&c| w.blocked(c)).collect();
            let mut k = 0;
            while k < all.len() {
                for n in DIRS.map(|d| all[k].offset(d.0, d.1)) {
                    if w.blocked(n) && !all.contains(&n) {
                        all.push(n);
                    }
                }
                if all[k].dist(at) > 7 {
                    return None;
                }
                k += 1;
            }
            Some(all.len())
        };
        let places = (0..w.h / 3).flat_map(|y| (0..w.w / 3).map(move |x| Pos::new(x * 3, y * 3))).filter(|c| w.free(*c));
        let (n, y, x) = places.filter_map(|c| rocks(c).map(|n| (n, c.y, c.x))).max()?;
        (n >= 8).then(|| Pos::new(x, y)).map(|at| (g, at))
    })
}

/// Border stones as near to a place as that.
fn stones_near(g: &Game, at: Pos, r: usize) -> usize {
    cells_near(at, r).filter(|c| g.border_stone(*c)).count()
}

/// Nobody can work below rocks and trees. They become the land of whoever has all the open fields
/// around them, with the last of these, so that no border stones stand around each of them.
#[test]
fn land_below_rocks_goes_with_what_is_around_it() {
    if install::find().is_none() {
        return;
    }
    let (mut g, at) = among_rocks().expect("rocks");
    let open: Vec<Pos> = cells_near(at, 9).filter(|&c| !g.world.blocked(c)).collect();
    let rocks: Vec<Pos> = cells_near(at, 5).filter(|&c| g.world.blocked(c)).collect();
    let bare = |g: &Game| rocks.iter().filter(|c| g.world.owner_at(**c) == 0).count();
    // from the outside in, one field beside a rock at the end
    let last = open.iter().copied().find(|c| rocks.iter().any(|r| r.dist(*c) == 1)).unwrap();
    for &c in open.iter().rev().filter(|c| **c != last) {
        g.pioneer_claim(1, c);
    }
    let missing = bare(&g);
    g.pioneer_claim(1, last);
    eprintln!("{} rocks and trees around {at:?}, {missing} left before the last field", rocks.len());
    assert!(missing > 0);
    assert_eq!((bare(&g), stones_near(&g, at, 5)), (0, 0));
    // somebody else's fields around them, one after the other: all theirs in the end
    open.iter().for_each(|&c| {
        let i = g.world.idx(c);
        g.world.owner[i] = 2;
        g.apply_owner_changes(&[c], &[]);
    });
    assert!(rocks.iter().all(|&c| g.world.owner_at(c) == 2));
}

/// The same with somebody's pioneers at work: when they have been everywhere, no stones are left
/// inside.
#[test]
fn pioneers_among_rocks_leave_no_stones() {
    if install::find().is_none() {
        return;
    }
    let (mut g, at) = among_rocks().expect("rocks");
    let ids: Vec<Id> = cells_near(at, 9).filter(|&c| g.world.free(c)).take(30).collect::<Vec<_>>().into_iter().map(|c| spawn(&mut g, 1, wusel_game::specialists::PIONEER, c)).collect();
    g.step(&[(1, Command::MoveSpecialists { player: 1, ids, to: at })]);
    let done = |g: &Game| cells_near(at, 9).all(|c| g.world.blocked(c) || g.world.owner_at(c) == 1);
    let ticks = (0..8000).find(|_| {
        g.step(&[]);
        done(&g)
    });
    eprintln!("done after {ticks:?} ticks");
    assert!(ticks.is_some(), "they did not get everywhere");
    assert_eq!(stones_near(&g, at, 4), 0);
    assert!(cells_near(at, 4).all(|c| g.world.owner_at(c) == 1));
}

/// People who wander about at the end of the map stay on it, and whoever is sent beyond it does not go.
#[test]
fn nobody_leaves_the_map() {
    let Some(mut g) = game(ROMAN) else { return };
    let (w, h) = (g.world.w, g.world.h);
    // (as near to each corner as somebody can stand)
    let corners = [Pos::new(0, 0), Pos::new(w - 1, 0), Pos::new(0, h - 1), Pos::new(w - 1, h - 1)];
    let mut there = Vec::new();
    for corner in corners {
        for i in 0..g.world.cells() {
            if g.world.pos(i).dist(corner) <= 12 {
                g.world.ground[i] = 16;
                g.world.flags[i] = 0;
            }
        }
        g.rebuild_tiling();
        there.push(spawn(&mut g, 1, 1, corner));
    }
    g.apply(1, &Command::Wander { player: 1, on: true });
    for _ in 0..3000 {
        g.step(&[]);
        let out = there.iter().filter_map(|id| g.entities.settler(*id)).find(|s| !g.world.inside(s.walker.target));
        assert!(out.is_none(), "{:?}", out.map(|s| s.walker.target));
    }
    g.apply(1, &Command::Wander { player: 1, on: false });
    let one = spawn(&mut g, 1, 1, corners[3]);
    let at = g.entities.get(one).unwrap().pos;
    g.entities.settler_mut(one).unwrap().walker.go(Pos::new(w - 1, h + 1), 0);
    run(&mut g, 5);
    assert!(g.entities.get(one).unwrap().pos.dist(at) <= 2);
}

/// Any number of specialists may be asked for, by a machine that means no good as well: also the least there is, which
/// has no opposite.
#[test]
fn any_number_of_specialists_can_be_wanted() {
    use wusel_game::specialists::GEOLOGIST;
    let Some(mut g) = game(ROMAN) else { return };
    run(&mut g, 1);
    let (player, at) = (1, g.players[0].start);
    let at = g.ground_meant(player, at);
    assert_ne!(g.eco_of(at), 0);
    for first in [i16::MAX, 1, 0, -1, i16::MIN] {
        for delta in [i16::MIN, -5, 5, i16::MAX] {
            let mut g = g.clone();
            g.apply(1, &Command::WantSpecialists { player, stype: GEOLOGIST, delta: first });
            g.apply(1, &Command::WantHere { player, stype: GEOLOGIST, delta, at });
            let sum = (i32::from(first) + i32::from(delta)).clamp(i16::MIN.into(), i16::MAX.into());
            assert_eq!(i32::from(g.wanted(player, GEOLOGIST, g.eco_of(at))), sum, "{first} and {delta}");
            run(&mut g, 60);
        }
    }
}

#[test]
fn dismissed_specialist_becomes_a_carrier() {
    let Some(mut g) = game(ROMAN) else { return };
    let start = g.players[0].start;
    let geo = spawn(&mut g, 1, wusel_game::specialists::GEOLOGIST, start);
    g.step(&[(
        1,
        Command::DismissSpecialists {
            player: 1,
            ids: vec![geo],
        },
    )]);
    assert_eq!(g.entities.settler(geo).unwrap().stype, 1);
    // the hammer lies on the ground
    run(&mut g, 2);
    let hammer = gd("HAMMER");
    assert!(cells_near(g.entities.get(geo).unwrap().pos, 10).any(|c| {
        g.entities
            .pile(g.world.pile[g.world.idx(c)])
            .is_some_and(|p| p.good == hammer)
    }));
}

/// A pile with available units owned by `player`, and its position.
fn a_pile_of(g: &Game, player: u8) -> Option<(Id, Pos)> {
    let start = g.players[player as usize - 1].start;
    cells_near(start, 30).find_map(|c| {
        let pid = g.world.pile[g.world.idx(c)];
        let p = g.entities.pile(pid)?;
        (p.available() > 0 && g.world.owner_at(c) == player && p.role != PileRole::Site)
            .then_some((pid, c))
    })
}

/// The cell owned by `player` nearest to `p` in `p`'s sector.
fn own_cell_near(g: &Game, player: u8, p: Pos) -> Option<Pos> {
    let sector = g.tiling().sector(&g.world, p);
    cells_near(p, 70).find(|&c| {
        g.world.inside(c)
            && g.world.owner_at(c) == player
            && g.world.free(c)
            && g.tiling().sector(&g.world, c) == sector
    })
}

#[test]
fn thief_steals_and_brings_the_good_home() {
    let Some(mut g) = game(ISSOS) else { return };
    let Some((pile, pc)) = a_pile_of(&g, 2) else {
        return;
    };
    let Some(home) = own_cell_near(&g, 1, pc) else {
        return;
    };
    let good = g.entities.pile(pile).unwrap().good;
    let before = g.entities.pile(pile).unwrap().amount;
    let thief = spawn(&mut g, 1, wusel_game::specialists::THIEF, home);
    let tpos = g.entities.get(thief).unwrap().pos;
    g.step(&[(
        1,
        Command::MoveSpecialists {
            player: 1,
            ids: vec![thief],
            to: pc,
        },
    )]);
    let t = run_until(&mut g, 6000, |g| {
        g.entities
            .settler(thief)
            .is_some_and(|s| s.carrying == good)
    });
    eprintln!("stolen after {t:?}");
    assert!(t.is_some(), "the thief takes a unit");
    let now = g.entities.pile(pile).map_or(0, |p| p.amount);
    assert!(now < before);
    // ... and drops it at home as a ground pile
    let t = run_until(&mut g, 6000, |g| {
        cells_near(tpos, 12).any(|c| {
            g.entities
                .pile(g.world.pile[g.world.idx(c)])
                .is_some_and(|p| p.good == good && p.role == PileRole::Anywhere)
        })
    });
    assert!(t.is_some(), "the good lies at the thief's home");
}

#[test]
fn thief_disguise_rules() {
    let Some(mut g) = game(ISSOS) else { return };
    let start = g.players[0].start;
    let thief = spawn(&mut g, 1, wusel_game::specialists::THIEF, start);
    run(&mut g, 46);
    assert!(g.is_disguised(thief), "disguised on own land");
    assert_eq!(g.target_props(thief).unwrap().1 & 3, 0, "not attackable");
    // an enemy soldier close by exposes him
    let p = g.entities.get(thief).unwrap().pos;
    unit(&mut g, 2, 29, p.offset(2, 0));
    run(&mut g, 16);
    assert!(!g.is_disguised(thief), "exposed");
}

#[test]
fn saboteur_damages_an_enemy_building() {
    let Some(mut g) = game(ISSOS) else { return };
    let b = place(&mut g, 2, "WOODCUTTERHUT");
    let at = g.entities.get(b).unwrap().pos;
    let hp = g.entities.get(b).unwrap().health;
    let sab = spawn(&mut g, 1, wusel_game::specialists::SABOTEUR, at.offset(0, 4));
    g.step(&[(
        1,
        Command::MoveSpecialists {
            player: 1,
            ids: vec![sab],
            to: at,
        },
    )]);
    let mut k = 0;
    let t = run_until(&mut g, 3000, |g| {
        k += 1;
        if k % 100 == 0 {
            eprintln!(
                "t{k}: {:?} pos {:?} act {:?} hp {}",
                g.specialist(sab),
                g.entities.get(sab).map(|e| e.pos),
                g.entities.settler(sab).map(|s| s.activity.clone()),
                g.entities.get(b).map_or(0, |e| e.health)
            );
        }
        g.entities.get(b).is_none_or(|e| !e.alive || e.health < hp)
    });
    eprintln!("damaged after {t:?}");
    assert!(t.is_some(), "the saboteur damages the building");
}

#[test]
fn idle_saboteurs_look_for_buildings_themselves() {
    let Some(mut g) = game(ISSOS) else { return };
    send_soldiers_away(&mut g, 2);
    let b = place(&mut g, 2, "WOODCUTTERHUT");
    let at = g.entities.get(b).unwrap().pos;
    let near = spawn(&mut g, 1, wusel_game::specialists::SABOTEUR, at.offset(0, 8));
    let far = spawn(&mut g, 1, wusel_game::specialists::SABOTEUR, at.offset(0, 20));
    let stood = g.entities.get(far).unwrap().pos;
    // 16 points, one each time he hits: 13 ticks, three out of four times
    let t = run_until(&mut g, 1500, |g| g.entities.get(b).is_none_or(|e| !e.alive));
    assert!(t.is_some_and(|t| t > 200), "nobody asked him to, he breaks it down ({t:?})");
    assert!(g.entities.get(near).is_some_and(|e| e.alive));
    assert_eq!(g.entities.get(far).unwrap().pos, stood, "too far away");
}

#[test]
fn residences_let_somebody_out_every_57_ticks() {
    let Some(mut g) = game(ROMAN) else { return };
    let b = place(&mut g, 1, "RESIDENCEMEDIUM");
    let inside = |g: &Game| g.entities.building(b).unwrap().to_release;
    let all = inside(&g);
    assert_eq!(all, 25);
    run(&mut g, 40);
    assert_eq!(all - inside(&g), 1);
    run(&mut g, 57 * 4);
    assert_eq!(all - inside(&g), 5);
}

/// The hut calls a wounded soldier to its door; the healer comes out, conjures, and the soldier is
/// well again.
#[test]
fn the_healer_cures_wounded_soldiers() {
    let Some(mut g) = game(ROMAN) else { return };
    let hut = place(&mut g, 1, "HEALERHUT");
    run_until(&mut g, 2000, |g| g.entities.building(hut).unwrap().worker_inside).expect("a healer");
    let at = g.entities.get(hut).unwrap().pos;
    // (the place it watches is far off at first)
    g.entities.building_mut(hut).unwrap().work_center = (8, 8);
    let sword = unit(&mut g, 1, 29, at.offset(8, 8));
    let hp = g.entities.get(sword).unwrap().health;
    run(&mut g, 100);
    assert_eq!(g.entities.building(hut).unwrap().counter, 0, "nobody is wounded");
    g.entities.get_mut(sword).unwrap().health = hp / 4;
    let healer = g.entities.building(hut).unwrap().worker;
    let mut seen = false;
    let done = run_until(&mut g, 2000, |g| {
        seen |= g.on_map(healer) || g.entities.settler(healer).is_some_and(|s| matches!(s.activity, wusel_game::entity::Activity::Job(_)));
        g.entities.get(sword).unwrap().health == hp
    });
    assert!(done.is_some_and(|t| t > 30), "{done:?}");
    assert!(seen, "the healer worked");
}

/// Every people's healer cures who was called to him. (In the first months of the History Edition some wounded were not
/// healed, and the Trojans' healer got another place for them: docs/settlers4-history-edition.md.)
#[test]
fn healers_of_all_peoples_cure() {
    let peoples = [(0, "roman01"), (1, "viking01"), (2, "maya01"), (4, "AO_trojan01")];
    for ((tribe, map), leave) in peoples.into_iter().flat_map(|p| [(p, false), (p, true)]) {
        let Some(mut g) = game(&format!("Map/Campaign/{map}.map")) else { return };
        assert_eq!(g.players[0].tribe, tribe);
        g.tweaks.healed_leave = leave;
        let hut = place(&mut g, 1, "HEALERHUT");
        run_until(&mut g, 3000, |g| g.entities.building(hut).unwrap().worker_inside).unwrap_or_else(|| panic!("{map}: a healer"));
        let at = g.entities.get(hut).unwrap().pos;
        g.entities.building_mut(hut).unwrap().work_center = (6, 6);
        // (two of them: the second one finds the place free again)
        let wounded = [6, 8].map(|n| unit(&mut g, 1, 29, at.offset(n, 6)));
        let hp = wounded.map(|w| g.entities.get(w).unwrap().health);
        for w in wounded {
            g.entities.get_mut(w).unwrap().health = 5;
        }
        let well = |g: &Game| wounded.iter().zip(hp).all(|(&w, hp)| g.entities.get(w).unwrap().health == hp);
        assert!(run_until(&mut g, 6000, well).is_some(), "{map}: both are well again");
    }
}

/// Tools that lie about.
fn lying_about(g: &Game, good: u8) -> u32 {
    let piles = g.entities.iter().filter(|e| e.alive).filter_map(|e| g.entities.pile(e.id));
    piles.filter(|p| p.good == good).map(|p| u32::from(p.amount)).sum()
}

/// The house of a woodcutter is torn down, and a geologist dies: who is what then, and whose tool
/// is left.
#[test]
fn tools_are_left_behind() {
    let after = |tools_left: u8| {
        let mut g = game("Map/Campaign/roman01.map")?;
        g.tweaks.tools_left = tools_left;
        let hut = place(&mut g, 1, "WOODCUTTERHUT");
        run_until(&mut g, 4_000, |g| g.entities.building(hut).unwrap().worker_inside).expect("somebody lives there");
        let cutter = g.entities.building(hut).unwrap().worker;
        let trade = g.entities.settler(cutter).unwrap().stype;
        let start = g.players[0].start;
        let geologist = spawn(&mut g, 1, 49, start);
        let axes = lying_about(&g, gd("AXE"));
        g.demolish(hut, true);
        let house = (g.entities.settler(cutter).unwrap().stype != trade, lying_about(&g, gd("AXE")) - axes);
        let tool = g.tool_of(g.tribe_of(1), 49);
        let tools = lying_about(&g, tool);
        g.kill_entity(geologist, 0);
        Some((house, lying_about(&g, tool) - tools))
    };
    let all: Vec<_> = (0..3).filter_map(after).collect();
    if !all.is_empty() {
        assert_eq!(all, [((false, 0), 0), ((true, 1), 0), ((true, 1), 1)]);
    }
}

#[test]
fn a_woodcutter_without_trees_says_so() {
    let Some(mut g) = game(ROMAN) else { return };
    let hut = place(&mut g, 1, "WOODCUTTERHUT");
    run_until(&mut g, 2000, |g| g.entities.building(hut).unwrap().worker_inside).expect("a woodcutter");
    let at = g.entities.get(hut).unwrap().pos;
    let told = |g: &Game| g.notices.iter().any(|n| *n == (1, at, wusel_game::notices::Notice::NoWood));
    assert!(run_until(&mut g, 1000, told).is_none(), "there are trees");
    for c in cells_near(at, 74).filter(|&c| g.world.inside(c)).collect::<Vec<_>>() {
        let i = g.world.idx(c);
        (g.world.deco[i], g.world.resource[i]) = (0, 0);
    }
    assert!(run_until(&mut g, 60_000, told).is_some(), "no wood, and not a word");
}

// ------------------------------------------------------------- military

#[test]
fn axe_warriors_attack_towers() {
    let Some(mut g) = game(ISSOS) else { return };
    run(&mut g, 2);
    let towers: Vec<Id> = g
        .mil
        .towers
        .keys()
        .copied()
        .filter(|&t| g.entities.get(t).is_some_and(|e| e.alive && e.owner == 2))
        .collect();
    let Some(&tower) = towers.first() else {
        return;
    };
    let tp = g.entities.get(tower).unwrap().pos;
    let hp = g.entities.get(tower).unwrap().health;
    g.players[0].tribe = 1; // Vikings: axe warrior stats
    let mut axes = Vec::new();
    for _ in 0..4 {
        axes.push(unit(&mut g, 1, 40, tp.offset(0, 6))); // axe warrior L3
    }
    let mut min = hp;
    let t = run_until(&mut g, 1500, |g| {
        let h = g
            .entities
            .get(tower)
            .filter(|e| e.alive)
            .map_or(0, |e| e.health);
        min = min.min(h);
        min <= hp - 10
    });
    eprintln!("tower {hp} → {min} after {t:?}");
    assert!(t.is_some(), "axe warriors hit the tower");
}

#[test]
fn squad_leader_regroups_his_group() {
    let Some(mut g) = game(ISSOS) else { return };
    let start = g.players[0].start;
    let c = own_cell_near(&g, 1, start.offset(0, 12)).unwrap();
    let leader = unit(&mut g, 1, 44, c);
    let mut ids = vec![leader];
    for k in 0..6 {
        ids.push(unit(&mut g, 1, 29, c.offset(-8 + k, 8)));
    }
    g.step(&[(
        1,
        Command::SetGroup {
            player: 1,
            group: 0,
            ids: ids.clone(),
        },
    )]);
    run(&mut g, 50);
    // first re-forming: everybody got a slot around the leader
    let lp = g.entities.get(leader).unwrap().pos;
    let r = wusel_game::squad::radius(ids.len()) + 4;
    for &m in &ids[1..] {
        let d = g.unit(m).unwrap().dest;
        assert!(
            d.is_some_and(|d| d.dist(lp) <= r),
            "member {m} sent next to the leader: {d:?}"
        );
    }
    // the leader walks: the group follows
    let to = own_cell_near(&g, 1, lp.offset(15, 0)).unwrap_or(lp.offset(10, 0));
    g.step(&[(
        1,
        Command::MoveUnits {
            player: 1,
            ids: vec![leader],
            to,
            flags: 4,
        },
    )]);
    // (whoever stands there steps out of the way of others, so where he is much later says nothing)
    let mut there = None;
    for tick in 0..600 {
        g.step(&[]);
        let lp = g.entities.get(leader).unwrap().pos;
        if tick % 45 == 0 {
            let u = g.unit(leader).unwrap();
            eprintln!("{tick}: leader at {lp:?} on his way to {:?}, {:?}", u.dest, u.mode);
        }
        if there.is_none() && lp.dist(to) <= 2 {
            eprintln!("{tick}: he is there");
            there = Some(tick);
        }
    }
    let lp = g.entities.get(leader).unwrap().pos;
    let near = ids[1..]
        .iter()
        .filter(|&&m| g.entities.get(m).unwrap().pos.dist(lp) <= r + 3)
        .count();
    eprintln!("leader at {lp:?} (to {to:?}), {near} of 6 near");
    assert!(there.is_some(), "leader arrived");
    assert!(near >= 4, "{near} members followed");
}

// ------------------------------------------------------------- objects

/// Flags of the rings 0, 1 and 2 around `p`: can one stand there, can one build there.
fn rings(g: &Game, p: Pos) -> [(usize, usize); 3] {
    use wusel_game::world::flag;
    [0usize, 1, 2].map(|r| {
        let sp = Spiral::get();
        let cells = &sp.entries[sp.first(r)..=sp.last(r)];
        let count = |f: u8| {
            let with = |e: &&wusel_game::grid::SpiralEntry| g.world.flag(p.offset(e.dx as i32, e.dy as i32), f);
            cells.iter().filter(with).count()
        };
        (count(flag::BLOCKED), count(flag::DECO))
    })
}

/// Foresters plant the trees of their people; on sand Mayas and Trojans take others.
#[test]
fn every_people_plants_its_own_trees() {
    let Some(mut g) = game(ROMAN) else { return };
    let start = g.players[0].start;
    let grass = [(0, 9..=10), (1, 9..=10), (2, 13..=14), (4, 15..=18)];
    let sand = [(0, 9..=10), (1, 9..=10), (2, 11..=12), (4, 11..=12)];
    for (ground, peoples) in [(16, grass), (64, sand)] {
        for (tribe, kinds) in peoples {
            let empty = |c: &Pos| g.world.inside(*c) && g.world.deco[g.world.idx(*c)] == 0 && g.world.map_obj[g.world.idx(*c)] == 0;
            let cells: Vec<Pos> = cells_near(start, 40).filter(empty).take(60).collect();
            let mut seen = std::collections::BTreeSet::new();
            for c in cells {
                let i = g.world.idx(c);
                g.world.ground[i] = ground;
                g.plant(c, wusel_game::ids::plant::TREE, tribe);
                seen.insert(g.world.deco[i]);
            }
            assert_eq!(seen, kinds.collect::<std::collections::BTreeSet<u16>>(), "people {tribe}, ground {ground}");
        }
    }
}

/// Foresters leave room between their trees: two free cells at least.
#[test]
fn planted_trees_stand_apart() {
    let Some(mut g) = game(ROMAN) else { return };
    let trees = |g: &Game| -> Vec<Pos> {
        let all = 0..g.world.deco.len();
        all.filter(|&i| wusel_game::nature::is_tree(g.world.deco[i])).map(|i| g.world.pos(i)).collect()
    };
    let old = trees(&g);
    let hut = place(&mut g, 1, "FORESTERHUT");
    run(&mut g, 6000);
    let (at, now) = (g.entities.get(hut).unwrap().pos, trees(&g));
    let new: Vec<Pos> = now.iter().copied().filter(|p| !old.contains(p) && p.dist(at) < 25).collect();
    let apart = |p: &Pos| now.iter().filter(|q| *q != p).map(|q| q.dist(*p)).min().unwrap_or(99);
    let mut gaps: Vec<i32> = new.iter().map(apart).collect();
    gaps.sort_unstable();
    assert!(gaps.len() >= 10, "{gaps:?}");
    assert!(gaps[0] >= 3, "{gaps:?}");
}

/// In the original no forester plants on a paved path. Where the rules say so he does, and it is grass again then.
#[test]
fn foresters_dig_up_paved_paths_where_the_rules_allow_it() {
    use wusel_game::agreed::{COMPUTERS_PLANT_PATHS, PATHS_PLANTED};
    use wusel_game::world::ground;
    for (rule, planted) in [(0, false), (COMPUTERS_PLANT_PATHS, false), (PATHS_PLANTED, true)] {
        let Some(mut g) = game(ROMAN) else { return };
        g.tweaks.agreed.given_up |= rule;
        let hut = place(&mut g, 1, "FORESTERHUT");
        let at = g.entities.get(hut).unwrap().pos;
        let wood: Vec<usize> = cells_near(at, 30).filter(|c| g.world.inside(*c)).map(|c| g.world.idx(c)).collect();
        let free: Vec<usize> = wood.into_iter().filter(|&i| ground::grass_family(g.world.ground[i]) && g.world.deco[i] == 0).collect();
        let trees = |g: &Game| -> Vec<usize> { free.iter().copied().filter(|&i| wusel_game::nature::is_tree(g.world.deco[i])).collect() };
        let mut some = Vec::new();
        for _ in 0..60 {
            // (whatever nobody walks on turns into grass by itself)
            free.iter().filter(|&&i| g.world.deco[i] == 0).for_each(|&i| g.world.ground[i] = ground::PAVED_PATH);
            run(&mut g, 100);
            let now = trees(&g);
            some.extend(now.iter().filter(|i| !some.contains(*i)).copied().collect::<Vec<_>>());
        }
        assert_eq!(some.len() >= 5, planted, "rule {rule}: {} trees", some.len());
        assert!(planted || some.is_empty(), "rule {rule}: {} trees", some.len());
        assert!(some.iter().all(|&i| g.world.ground[i] != ground::PAVED_PATH));
    }
}

/// A site may be placed where a forester or a farmer wants to plant and has not come yet: then he
/// plants nothing there.
#[test]
fn nobody_plants_on_a_building_site() {
    for (hut, tree) in [("FORESTERHUT", true), ("GRAINFARM", false)] {
        let Some(mut g) = game(ROMAN) else { return };
        let hut = place(&mut g, 1, hut);
        let mut tried = 0;
        for _ in 0..12_000 {
            g.step(&[]);
            // somebody is on his way to a place that he has reserved
            let aim = g.entities.iter().filter(|e| e.alive).find_map(|e| match &e.kind {
                Kind::Settler(s) => match &s.activity {
                    Activity::Job(r) if r.building == hut && r.reserved && r.walking => r.target,
                    _ => None,
                },
                _ => None,
            });
            let Some(aim) = aim else { continue };
            let small = bt("WOODCUTTERHUT");
            let Some(at) = cells_near(aim, 3).find(|&c| g.check_build(1, small, c).is_some()) else { continue };
            let Some(site) = g.place_site(1, small, at) else { continue };
            if !g.is_built_on(aim) {
                g.apply(1, &Command::Demolish { id: site });
                continue;
            }
            tried += 1;
            run(&mut g, 200);
            let there = g.world.deco[g.world.idx(aim)];
            let planted = if tree { wusel_game::nature::is_tree(there) } else { wusel_game::crops::is_crop(there) };
            assert!(!planted, "{there} was planted at {aim:?} on the site at {at:?}");
            if tried == 3 {
                break;
            }
        }
        assert!(tried > 0, "no site was placed where somebody wanted to plant");
    }
}

/// A tree keeps the ground around it from being built on, a heap of stones blocks it: until it
/// is gone. Then everything is free again.
#[test]
fn felled_trees_and_quarried_stones_free_their_ground() {
    let Some(mut g) = game(ROMAN) else { return };
    let at = open_cell(&g, g.players[0].start);
    // a planted tree
    g.plant(at, wusel_game::ids::plant::TREE, 0);
    assert_eq!(rings(&g, at), [(1, 1), (0, 6), (0, 0)]);
    run(&mut g, 31 * 130);
    assert_eq!(rings(&g, at), [(1, 1), (0, 6), (0, 0)], "grown");
    for _ in 0..20 {
        g.work_on_object(at);
    }
    g.gather_from(at);
    run(&mut g, 31 * 20);
    assert_eq!(g.world.deco[g.world.idx(at)], 0, "felled and gone");
    assert_eq!(rings(&g, at), [(0, 0); 3], "room to build again");
    // a heap of the map, alone on its ground
    let heap = cells_near(at, 74)
        .filter(|&c| g.world.inside(c) && wusel_game::nature::stone_size(g.world.deco[g.world.idx(c)]).is_some())
        .find(|&c| {
            rings(&g, c) == [(1, 1), (6, 6), (0, 12)]
                && cells_near(c, 5).skip(1).all(|q| !g.world.inside(q) || g.world.deco[g.world.idx(q)] == 0)
                && cells_near(c, 3).all(|q| g.world.inside(q) && g.world.ground[g.world.idx(q)] == 16)
        });
    if let Some(c) = heap {
        while g.world.deco[g.world.idx(c)] != 0 {
            assert!(g.gather_from(c));
        }
        assert_eq!(rings(&g, c), [(0, 0); 3], "nothing in the way where the stones were");
    }
}

// ------------------------------------------------------------- spells

fn open_cell(g: &Game, p: Pos) -> Pos {
    cells_near(p, 40)
        .find(|&c| {
            cells_near(c, 4).all(|n| {
                g.world.free(n)
                    && g.world.flags[g.world.idx(n)] & 0x7F == 0
                    && g.world.ground[g.world.idx(n)] >> 4 == 1
                    && g.world.pile[g.world.idx(n)] == 0
                    && g.world.deco[g.world.idx(n)] == 0
            })
        })
        .expect("open cell")
}

fn anywhere_units(g: &Game) -> u32 {
    g.entities
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Pile(p) if e.alive && p.role == PileRole::Anywhere => Some(p.amount as u32),
            _ => None,
        })
        .sum()
}

#[test]
fn gift_and_convert_goods() {
    let Some(mut g) = game(ROMAN) else { return };
    let c = open_cell(&g, g.players[0].start);
    let before = anywhere_units(&g);
    g.cast_spell_free(1, 0, c);
    let after = anywhere_units(&g);
    eprintln!("gift: {before} → {after} units");
    assert!(after > before);
    // the piles lie close together, but no two side by side
    let gifts: Vec<Pos> = g
        .entities
        .iter()
        .filter(|e| e.alive && e.pos.dist(c) <= 4 && matches!(&e.kind, Kind::Pile(_)))
        .map(|e| e.pos)
        .collect();
    assert!(gifts.len() >= 3, "{gifts:?}");
    for (k, p) in gifts.iter().enumerate() {
        assert!(gifts[k + 1..].iter().all(|q| p.dist(*q) > 1), "{gifts:?}");
    }
    // Roman convert: fish → stone (engine default), 6 units
    let p = cells_near(c, 6)
        .find(|&q| g.world.free(q) && g.world.pile[g.world.idx(q)] == 0)
        .unwrap();
    let fish = gd("FISH");
    let pid = g.create_pile(p, fish, 4, PileRole::Storage, 0).unwrap();
    g.cast_spell_free(1, 1, p);
    assert_eq!(g.entities.pile(pid).unwrap().good, gd("STONE"));
}

/// `Tweaks::converted_beside`: nothing changes inside a store.
#[test]
fn converted_goods_lie_beside_the_store() {
    let Some(mut g) = game(ROMAN) else { return };
    g.tweaks.converted_beside = true;
    let (fish, stone) = (gd("FISH"), gd("STONE"));
    let c = open_cell(&g, g.players[0].start);
    let free = |g: &Game| cells_near(c, 6).find(|&q| g.world.free(q) && g.world.pile[g.world.idx(q)] == 0).unwrap();
    for role in [PileRole::Storage, PileRole::Trade] {
        let at = free(&g);
        let pid = g.create_pile(at, fish, 4, role, 0).unwrap();
        let before = anywhere_units(&g);
        g.cast_spell_free(1, 1, at);
        // (an empty slot of a marketplace has no good)
        assert!(g.entities.pile(pid).is_none_or(|p| p.amount == 0 && p.good != stone), "{role:?}");
        assert!(anywhere_units(&g) >= before + 4, "{role:?}");
        let beside = |e: &&wusel_game::entity::Entity| matches!(&e.kind, Kind::Pile(p) if e.alive && p.good == stone && p.role == PileRole::Anywhere);
        assert!(g.entities.iter().filter(beside).any(|e| e.pos != at && e.pos.dist(at) <= 8), "{role:?}");
    }
    // What lies about changes where it lies.
    let at = free(&g);
    let pid = g.create_pile(at, fish, 4, PileRole::Anywhere, 0).unwrap();
    g.cast_spell_free(1, 1, at);
    assert_eq!(g.entities.pile(pid).map(|p| (p.good, p.amount)), Some((stone, 4)));
}

#[test]
fn food_spells() {
    // Roman: more fish
    if let Some(mut g) = game(ROMAN) {
        let start = g.players[0].start;
        let water = cells_near(start, 70).find(|&c| {
            g.world.inside(c) && {
                let i = g.world.idx(c);
                g.world.ground[i] >> 4 == 0 && g.world.resource[i] >> 4 == 0
            }
        });
        if let Some(w) = water {
            let total = |g: &Game| -> u32 {
                cells_near(w, 15)
                    .filter(|c| g.world.inside(*c))
                    .map(|c| g.world.resource[g.world.idx(c)])
                    .filter(|r| r >> 4 == 0)
                    .map(|r| (r & 15) as u32)
                    .sum()
            };
            let before = total(&g);
            g.cast_spell_free(1, 2, w);
            let after = total(&g);
            eprintln!("more fish: {before} → {after}");
            assert!(after >= before + 40, "40..60 fish added");
        }
    }
    // Viking: more game
    if let Some(mut g) = game(VIKING) {
        run(&mut g, 1);
        let n = g.animals.count();
        let c = open_cell(&g, g.players[0].start);
        g.cast_spell_free(1, 2, c);
        eprintln!("more game: {n} → {}", g.animals.count());
        assert!(g.animals.count() >= n + 4);
    }
    // Maya: faster crops
    if let Some(mut g) = game(MAYA) {
        let c = open_cell(&g, g.players[0].start);
        g.plant(c, wusel_game::ids::plant::GRAIN, 0);
        let crop = g
            .entities
            .iter()
            .find(|e| e.pos == c && matches!(e.kind, Kind::Deco(_)))
            .map(|e| e.id)
            .expect("growing crop");
        g.cast_spell_free(1, 2, c);
        assert!(g.spells.fast_crops.contains_key(&crop));
    }
}

#[test]
fn terrain_resources_and_stones() {
    // Maya terrain: grass → desert (engine default), ring by ring
    if let Some(mut g) = game(MAYA) {
        let c = open_cell(&g, g.players[0].start);
        g.cast_spell_free(1, 3, c);
        run(&mut g, 100);
        let desert = cells_near(c, 8)
            .filter(|&q| g.world.ground[g.world.idx(q)] >> 4 == 4)
            .count();
        eprintln!("terrain: {desert} desert cells");
        assert!(desert > 30);
        // Maya special: rain of stone
        let c2 = open_cell(&g, c.offset(20, 0));
        let stones = |g: &Game| {
            cells_near(c2, 8)
                .filter(|&q| wusel_game::nature::stone_size(g.world.deco[g.world.idx(q)]).is_some())
                .count()
        };
        let before = stones(&g);
        g.cast_spell_free(1, 7, c2);
        assert!(stones(&g) >= before + 3, "stones fell");
    }
    // Roman special: more resources in the mountains
    if let Some(mut g) = game(ROMAN) {
        let start = g.players[0].start;
        let m = cells_near(start, 70).find(|&c| {
            g.world.inside(c) && {
                let r = g.world.resource[g.world.idx(c)];
                (1..=5).contains(&(r >> 4)) && (1..=10).contains(&(r & 15))
            }
        });
        if let Some(m) = m {
            let total = |g: &Game| -> u32 {
                cells_near(m, 20)
                    .filter(|c| g.world.inside(*c))
                    .map(|c| g.world.resource[g.world.idx(c)])
                    .filter(|r| (1..=5).contains(&(r >> 4)))
                    .map(|r| (r & 15) as u32)
                    .sum()
            };
            let before = total(&g);
            g.cast_spell_free(1, 7, m);
            eprintln!("more resources: {before} → {}", total(&g));
            assert!(total(&g) >= before + 40);
        }
    }
}

/// Desert ends in its border pictures and keeps away from paths; snow becomes rock.
#[test]
fn changed_ground_has_borders() {
    const PATH: u8 = 28;
    let Some(mut g) = game(MAYA) else { return };
    let c = open_cell(&g, g.players[0].start);
    for q in cells_near(c, 9) {
        let i = g.world.idx(q);
        (g.world.ground[i], g.world.deco[i]) = (16, 0);
    }
    let path = c.offset(5, 0);
    let i = g.world.idx(path);
    g.world.ground[i] = PATH;
    g.cast_spell_free(1, 3, c);
    run(&mut g, 40);
    let ground = |g: &Game, q: Pos| g.world.ground[g.world.idx(q)];
    assert_eq!(ground(&g, c), 64);
    assert_eq!(ground(&g, path), PATH);
    assert!(cells_near(path, 2).all(|q| ground(&g, q) >> 4 != 4), "grass stays along the path");
    for q in cells_near(c, 7).filter(|&q| ground(&g, q) == 64) {
        assert!(cells_near(q, 1).all(|n| ground(&g, n) >> 4 == 4), "bare desert next to grass at {q:?}");
    }

    let snow = g.world.idx(c);
    g.world.ground[snow] = 0x80;
    g.cast_spell_free(1, 3, c);
    run(&mut g, 3);
    assert_eq!(ground(&g, c) >> 4, 2, "the snow has melted");
}

// ------------------------------------------------------------- economy mode

#[test]
fn economy_mode_victory_after_one_hour() {
    let Some(d) = install::find() else { return };
    let Ok(map) = MapFile::open(&d.join(ISSOS)) else {
        eprintln!("skipped: no {ISSOS}");
        return;
    };
    let mut setup = wusel_game::script::GameSetup::from_map(&map);
    setup.mode = 3;
    let goods = [
        "WINE",
        "MEAD",
        "TEQUILA",
        "SUNFLOWEROIL",
        "HONEY",
        "AGAVE",
        "GOOSE",
    ];
    for (k, n) in goods.iter().enumerate() {
        setup.economy_goods[k] = gd(n);
    }
    let mut g = Game::from_map_with(&map, rules(), setup).unwrap();
    for (i, mp) in g.mil.players.iter_mut().enumerate() {
        mp.alliance = if i == 0 { 1 } else { 2 };
    }
    for n in &goods[..4] {
        give(&mut g, 1, gd(n), 8);
    }
    run(&mut g, 400);
    assert_eq!(g.winner(), None, "no winner before one hour");
    // one hour of game time: 3600 seconds of 14 ticks
    g.tick = 50_380;
    let t = run_until(&mut g, 40, |g| g.winner().is_some());
    eprintln!("economy winner {:?} at tick {}", g.winner(), g.tick);
    assert!(t.is_some());
    assert_eq!(
        g.winner(),
        Some(1),
        "team 1 has more goods in more categories"
    );
}

// ------------------------------------------------------------- determinism

#[test]
fn civil_features_are_deterministic_and_resumable() {
    let Some(mut a) = game(ISSOS) else { return };
    run(&mut a, 1);
    let hut = place(&mut a, 1, "HUNTERHUT");
    give(&mut a, 1, gd("BOW"), 1);
    let at = a.entities.get(hut).unwrap().pos;
    let eco = a.entity_eco(hut);
    let mut added = 0;
    for c in cells_near(at, 8) {
        if added < 3 && a.eco_of(c) == eco && a.add_animal(9, c).is_some() {
            added += 1;
        }
    }
    let start = a.players[0].start;
    let geo = spawn(&mut a, 1, wusel_game::specialists::GEOLOGIST, start);
    let pio = spawn(&mut a, 1, wusel_game::specialists::PIONEER, start);
    let border = border_cell(&a, 1).unwrap_or(start);
    let thief = spawn(&mut a, 1, wusel_game::specialists::THIEF, start);
    let target = a_pile_of(&a, 2).map_or(start, |p| p.1);
    let leader = unit(&mut a, 1, 44, start.offset(0, 10));
    let mut grp = vec![leader];
    for k in 0..4 {
        grp.push(unit(&mut a, 1, 29, start.offset(k, 12)));
    }
    let cmds = vec![
        (
            10,
            Command::MoveSpecialists {
                player: 1,
                ids: vec![geo],
                to: start.offset(6, 6),
            },
        ),
        (
            12,
            Command::Move {
                id: pio,
                to: border,
            },
        ),
        (
            15,
            Command::MoveSpecialists {
                player: 1,
                ids: vec![thief],
                to: target,
            },
        ),
        (
            20,
            Command::SetGroup {
                player: 1,
                group: 1,
                ids: grp.clone(),
            },
        ),
        (
            700,
            Command::MoveUnits {
                player: 1,
                ids: vec![leader],
                to: start.offset(8, 14),
                flags: 0,
            },
        ),
    ];
    let mut b = a.clone();
    let play = |g: &mut Game, from: u32, to: u32| {
        for t in from..to {
            let now: Vec<(u8, Command)> = cmds
                .iter()
                .filter(|c| c.0 == t)
                .map(|c| (1u8, c.1.clone()))
                .collect();
            g.step(&now);
        }
    };
    play(&mut a, 0, 1800);
    play(&mut b, 0, 900);
    let bytes = bincode::serialize(&b).unwrap();
    let mut c: Game = bincode::deserialize(&bytes).unwrap();
    c.rebuild_derived(rules());
    play(&mut c, 900, 1800);
    assert_eq!(a.state_hash(), c.state_hash());
    assert_eq!(a.animals.count(), c.animals.count());
}
