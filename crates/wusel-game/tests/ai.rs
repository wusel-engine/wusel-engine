//! Computer players on real maps; the tests skip silently when the game
//! data is not installed.

use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Kind, PileRole};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

fn rules() -> Arc<wusel_game::rules::Rules> {
    static R: OnceLock<Arc<wusel_game::rules::Rules>> = OnceLock::new();
    R.get_or_init(|| {
        Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), false).unwrap())
    })
    .clone()
}

fn game(map: &str) -> Option<Game> {
    let d = install::find()?;
    let map = MapFile::open(&d.join(map)).ok()?;
    Some(Game::from_map(&map, rules()).unwrap())
}

const RUSH: &str = "Map/Multiplayer/Rush Puppy.map";

/// Finished, manned buildings of a type.
fn running(g: &Game, p: u8, btype: u16) -> usize {
    g.entities
        .iter()
        .filter(|e| e.alive && e.owner == p)
        .filter(|e| {
            matches!(&e.kind, Kind::Building(b) if b.btype == btype && b.site.is_none() && b.worker_inside)
        })
        .count()
}

fn finished(g: &Game, p: u8) -> usize {
    g.entities
        .iter()
        .filter(|e| e.alive && e.owner == p)
        .filter(|e| matches!(&e.kind, Kind::Building(b) if b.site.is_none()))
        .count()
}

fn land(g: &Game, p: u8) -> usize {
    g.world.owner.iter().filter(|&&o| o == p).count()
}

/// A stonecutter of a computer player whose stones run out goes on in the square next to him that
/// has some; he is only given up when none is left around.
#[test]
fn a_stonecutter_moves_on_before_he_is_given_up() {
    let Some(mut g) = game(RUSH) else { return };
    g.step(&[(0, Command::SetAi { player: 1, level: 2 })]);
    let hut = |g: &Game| {
        let is = |b: &wusel_game::entity::Building| b.btype == 4 && b.site.is_none() && b.worker_inside;
        g.entities.iter().find(|e| e.alive && e.owner == 1 && matches!(&e.kind, Kind::Building(b) if is(b))).map(|e| (e.id, e.pos))
    };
    let (id, at) = (0..4_000).find_map(|_| {
        g.step(&[]);
        hut(&g)
    })
    .expect("a stonecutter");
    let eco = g.entity_eco(id);
    let clear = |g: &mut Game| {
        for i in 0..g.world.cells() {
            if g.world.resource[i] >> 4 == 6 && g.world.pos(i).dist(at) < 60 {
                g.world.resource[i] = 0;
            }
        }
    };
    clear(&mut g);
    let square = |p: Pos| (p.x / 16, p.y / 16);
    let area = |g: &Game| g.entities.building(id).map(|b| square(at.offset(b.work_center.0, b.work_center.1)));
    let here = area(&g).unwrap();
    // two stones in another square
    let there = (Spiral::get().up_to(24).iter())
        .map(|e| at.offset(e.dx as i32, e.dy as i32))
        .find(|&p| {
            let (s, own) = (square(p), square(at));
            s != here && (s.0 - own.0).abs() <= 1 && (s.1 - own.1).abs() <= 1 && g.eco_of(p) == eco && g.eco_of(p.offset(2, 2)) == eco
        })
        .expect("land around him");
    let i = g.world.idx(there);
    g.world.resource[i] = 0x62;
    let moved = (0..2_500).any(|_| {
        g.step(&[]);
        assert!(area(&g).is_some(), "given up too early");
        area(&g) == Some(square(there))
    });
    assert!(moved, "he works in {:?}, the stones lie in {:?}", area(&g), square(there));
    clear(&mut g);
    assert!((0..2_500).any(|_| {
        g.step(&[]);
        g.entities.get(id).is_none_or(|e| !e.alive || e.pos != at)
    }));
}

/// A forester comes as soon as there is a woodcutter's site, not when the hut is finished.
#[test]
fn a_woodcutters_site_asks_for_a_forester() {
    let Some(mut g) = game(RUSH) else { return };
    let players = 1..=g.players.len() as u8;
    for player in players.clone() {
        g.step(&[(0, Command::SetAi { player, level: 2 })]);
    }
    let of = |g: &Game, player: u8, btype: u16, built: bool| {
        let is = |b: &wusel_game::entity::Building| b.btype == btype && b.site.is_none() == built;
        g.entities.iter().any(|e| e.alive && e.owner == player && matches!(&e.kind, Kind::Building(b) if is(b)))
    };
    // who has one before his first woodcutter works
    let early = (0..4_000).any(|_| {
        g.step(&[]);
        players.clone().any(|p| of(&g, p, 2, false) && of(&g, p, 1, false) && !of(&g, p, 1, true))
    });
    assert!(early, "no forester before a woodcutter is finished");
}

/// (1) An AI builds up a working economy on a multiplayer map with start
/// resources: wood chain running, sites placed and finished, land grows.
#[test]
fn ai_builds_economy() {
    let Some(mut g) = game(RUSH) else { return };
    let (b0, l0) = (finished(&g, 1), land(&g, 1));
    g.step(&[(
        0,
        Command::SetAi {
            player: 1,
            level: 2,
        },
    )]);
    assert_eq!(g.ai_level(1), 2);
    assert_eq!(g.ai_level(2), 0);
    let mut ok_at = None;
    for t in 0..14_000u32 {
        g.step(&[]);
        if t % 500 == 0
            && running(&g, 1, 1) >= 2
            && running(&g, 1, 3) >= 1
            && g.players[0].produced[7] > 0
            && finished(&g, 1) >= b0 + 5
            && land(&g, 1) > l0
        {
            ok_at = Some(t);
            break;
        }
    }
    eprintln!("{} (b0 {b0} land0 {l0}); ok at {ok_at:?}", summary(&g, 1));
    assert!(ok_at.is_some(), "economy did not grow: {}", summary(&g, 1));
    // the human neighbour was not touched
    assert_eq!(finished(&g, 2), {
        let g2 = game(RUSH).unwrap();
        finished(&g2, 2)
    });
}

/// Hand a player a finished barracks with weapons and extra soldiers
/// (test scaffolding: the economy would need an hour to get there).
fn arm(g: &mut Game, p: u8, soldiers: usize) -> wusel_game::entity::Id {
    let start = g.players[p as usize - 1].start;
    let at = Spiral::get()
        .up_to(40)
        .iter()
        .map(|e| start.offset(e.dx as i32, e.dy as i32))
        .find(|&c| g.check_build(p, 24, c).is_some())
        .expect("barracks site");
    let b = g.place_finished_building(p, 24, at).unwrap();
    for pid in g.entities.building(b).unwrap().piles.clone() {
        let pl = g.entities.pile_mut(pid).unwrap();
        if pl.role == PileRole::Deliver {
            pl.amount = 8;
        }
    }
    // spread the extra soldiers over a ring around the start
    let ring: Vec<_> = Spiral::get().entries[Spiral::get().first(14)..Spiral::get().last(14)]
        .iter()
        .map(|e| start.offset(e.dx as i32, e.dy as i32))
        .filter(|&c| g.world.free(c) && g.world.owner_at(c) == p)
        .collect();
    for k in 0..soldiers {
        let stype = if k % 3 == 2 { 32 } else { 29 };
        let c = ring[(k * ring.len() / soldiers.max(1)) % ring.len()];
        let id = g.spawn_settler(p, stype, c).unwrap();
        g.make_unit(id);
    }
    // two more small towers (more defence goals → several squads)
    for r in [18usize, 24] {
        let t = Spiral::get().entries[Spiral::get().first(r)..Spiral::get().last(r)]
            .iter()
            .map(|e| start.offset(e.dx as i32, e.dy as i32))
            .find(|&c| g.check_build(p, 46, c).is_some());
        if let Some(t) = t {
            g.place_finished_building(p, 46, t);
        }
    }
    b
}

/// (2) Two AIs on a small 2-player map recruit soldiers and attack.
#[test]
fn two_ais_fight() {
    let Some(mut g) = game(RUSH) else { return };
    for p in 1..=2 {
        arm(&mut g, p, 20);
        g.set_ai(p, 2);
        // attack after one minute instead of 45
        g.ai_set_var(p, "AttackDelay", [1, 1, 1]);
        // equal armies: drop the 175/225 % superiority requirement
        g.ai_set_var(p, "AttackThresholdPartial", [50, 50, 50]);
        g.ai_set_var(p, "AttackThresholdTotal", [50, 50, 50]);
    }
    let mut fought = None;
    for t in 0..30_000u32 {
        g.step(&[]);
        if t % 500 == 0 {
            let produced: u32 = g.mil.players.iter().map(|m| m.soldiers_produced).sum();
            let attacks: u32 =
                g.ai.players
                    .iter()
                    .filter_map(|p| p.mil.as_ref())
                    .map(|m| m.attacks)
                    .sum();
            let kills: u32 = g.mil.players.iter().map(|m| m.kills).sum();
            if t % 2500 == 0 {
                eprintln!("t{t}: produced {produced} attacks {attacks} kills {kills}");
                for p in 1..=2 {
                    eprintln!("  {}", summary(&g, p));
                    if let Some(m) = &g.ai.players[p as usize - 1].mil {
                        eprintln!(
                            "    squads {:?} attack {} goals {} off {} recruit {:?}",
                            m.squads
                                .iter()
                                .map(|s| (s.kind, s.members.len()))
                                .collect::<Vec<_>>(),
                            m.attack.state,
                            m.goals.len(),
                            m.off.len(),
                            g.mil.players[p as usize - 1].recruit
                        );
                    }
                }
            }
            if produced > 0 && attacks > 0 && kills > 0 {
                fought = Some(t);
                break;
            }
        }
    }
    assert!(fought.is_some(), "no fight");
}

/// (3) A game with AI players resumed from a snapshot continues exactly
/// like the uninterrupted one.
#[test]
fn ai_game_is_deterministic_and_resumable() {
    let Some(mut a) = game(RUSH) else { return };
    a.step(&[
        (
            0,
            Command::SetAi {
                player: 1,
                level: 1,
            },
        ),
        (
            0,
            Command::SetAi {
                player: 2,
                level: 2,
            },
        ),
    ]);
    let mut b = a.clone();
    for _ in 0..3000 {
        a.step(&[]);
    }
    for _ in 0..1700 {
        b.step(&[]);
    }
    let bytes = bincode::serialize(&b).unwrap();
    let mut c: Game = bincode::deserialize(&bytes).unwrap();
    c.rebuild_derived(rules());
    for _ in 1700..3000 {
        c.step(&[]);
    }
    assert!(a.ai.players[0].eco.is_some() && a.ai.players[1].mil.is_some());
    assert!(finished(&a, 1) > 0);
    assert_eq!(a.state_hash(), c.state_hash());
}

#[test]
#[ignore]
fn diag_map_start() {
    for m in [
        "Map/Multiplayer/Issos Brawl.map",
        "Map/Multiplayer/Massada.map",
        "Map/Multiplayer/Marathon.map",
        "Map/Multiplayer/InTrouble.map",
    ] {
        let Some(g) = game(m) else { return };
        eprintln!("{m}: size {}×{}", g.world.w, g.world.h);
        for p in 1..=g.players.len() as u8 {
            let mut b = BTreeMap::new();
            let mut s = BTreeMap::new();
            let mut goods = BTreeMap::new();
            for e in g.entities.iter().filter(|e| e.owner == p) {
                match &e.kind {
                    Kind::Building(x) => *b.entry(x.btype).or_insert(0) += 1,
                    Kind::Settler(x) => *s.entry(x.stype).or_insert(0) += 1,
                    Kind::Pile(x) => *goods.entry(x.good).or_insert(0) += x.amount as u32,
                    _ => {}
                }
            }
            let land = g.world.owner.iter().filter(|&&o| o == p).count();
            eprintln!(
                "  p{p} tribe {} start {:?} land {land}\n    buildings {b:?}\n    settlers {s:?}\n    goods {goods:?}",
                g.players[p as usize - 1].tribe,
                g.players[p as usize - 1].start
            );
        }
    }
}

#[test]
#[ignore]
fn diag_stones() {
    for m in [
        "Map/Multiplayer/Rush Puppy.map",
        "Map/Multiplayer/Borderline.map",
        "Map/Multiplayer/Massada.map",
        "Map/Campaign/roman01.map",
    ] {
        let Some(g) = game(m) else { return };
        let mut total = 0;
        let mut open = 0;
        let mut by_obj = BTreeMap::new();
        for i in 0..g.world.cells() {
            let r = g.world.resource[i];
            if r >> 4 == 6 && r & 15 > 0 {
                total += 1;
                let p = g.world.pos(i);
                let free = wusel_game::grid::DIRS
                    .iter()
                    .any(|&(dx, dy)| !g.world.blocked(p.offset(dx, dy)));
                if free {
                    open += 1;
                }
                *by_obj.entry((g.world.deco[i], free)).or_insert(0) += 1;
            }
        }
        eprintln!("{m}: stone cells {total}, with a free neighbour {open}; {by_obj:?}");
    }
}

fn summary(g: &Game, p: u8) -> String {
    let mut b = BTreeMap::new();
    let mut sites = 0;
    for e in g.entities.iter().filter(|e| e.owner == p && e.alive) {
        if let Kind::Building(x) = &e.kind {
            if x.site.is_some() {
                sites += 1;
            } else {
                *b.entry(x.btype).or_insert(0) += 1;
            }
        }
    }
    let land = g.world.owner.iter().filter(|&&o| o == p).count();
    let st = g.stock(p);
    let units = g
        .mil
        .units
        .keys()
        .filter(|&&id| g.entities.get(id).is_some_and(|e| e.owner == p))
        .count();
    format!(
        "p{p} land {land} sites {sites} built {b:?} carriers {} boards {} stone {} logs {} units {units}",
        g.count_settlers(p, 1),
        st[7],
        st[32],
        st[22],
    )
}

#[test]
#[ignore]
fn diag_ai_economy() {
    let map = std::env::var("AI_MAP").unwrap_or("Map/Multiplayer/Rush Puppy.map".into());
    let ticks: u32 = std::env::var("AI_TICKS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20000);
    let Some(mut g) = game(&map) else { return };
    for p in 1..=g.players.len() as u8 {
        g.set_ai(p, 2);
    }
    let t0 = std::time::Instant::now();
    let mut worst = std::time::Duration::ZERO;
    for t in 1..=ticks {
        let s = std::time::Instant::now();
        g.step(&[]);
        worst = worst.max(s.elapsed());
        if t % 2000 == 0 {
            eprintln!("t{t} ({:?}, worst tick {:?})", t0.elapsed(), worst);
            for p in 1..=g.players.len() as u8 {
                eprintln!("  {}", summary(&g, p));
                let pa = &g.ai.players[p as usize - 1];
                if let Some(e) = &pa.eco {
                    eprintln!(
                        "    entries {} requests {} job {:?} alert {}",
                        e.entries.len(),
                        e.requests.len(),
                        e.job.as_ref().map(|j| (j.steps.clone(), j.step)),
                        e.alert
                    );
                    let sites: Vec<(u16, u8)> = e
                        .entries
                        .iter()
                        .filter_map(|(_, x)| match x {
                            wusel_game::ai::eco::Entry::Site(s) => Some((s.btype, s.state)),
                            _ => None,
                        })
                        .collect();
                    eprintln!("    site events {sites:?}");
                    let st = g.stock(p);
                    eprintln!(
                        "    tools axe {} pick {} saw {} hammer {} shovel {}; diggers {} builders {} produced boards {} stone {} logs {}",
                        st[4],
                        st[25],
                        st[28],
                        st[18],
                        st[31],
                        g.count_settlers(p, 2),
                        g.count_settlers(p, 3),
                        g.players[p as usize - 1].produced[7],
                        g.players[p as usize - 1].produced[32],
                        g.players[p as usize - 1].produced[22],
                    );
                    for e in g.entities.iter().filter(|e| e.owner == p) {
                        if let Kind::Building(x) = &e.kind {
                            if x.site.is_none() && (x.btype == 1 || x.btype == 4) {
                                let c = e.pos.offset(x.work_center.0, x.work_center.1);
                                let kind = if x.btype == 1 { 7 } else { 6 };
                                let n = wusel_game::grid::Spiral::get()
                                    .up_to(12)
                                    .iter()
                                    .map(|s| c.offset(s.dx as i32, s.dy as i32))
                                    .filter(|q| g.world.inside(*q))
                                    .filter(|q| {
                                        let r = g.world.resource[g.world.idx(*q)];
                                        r >> 4 == kind && r & 15 > 0
                                    })
                                    .count();
                                eprintln!(
                                    "      bld {} type {} at {:?} center {:?} res-in-12 {n} worker {} inside {} role {:?} working {}",
                                    e.id,
                                    x.btype,
                                    e.pos,
                                    c,
                                    x.worker,
                                    x.worker_inside,
                                    x.role,
                                    x.working
                                );
                                if x.btype == 4 {
                                    let eco = g.entity_eco(e.id);
                                    for s in wusel_game::grid::Spiral::get().up_to(12) {
                                        let q = c.offset(s.dx as i32, s.dy as i32);
                                        let i = g.world.idx(q);
                                        let r = g.world.resource[i];
                                        if r >> 4 == 6 && r & 15 > 0 {
                                            let neco: Vec<u32> = wusel_game::grid::DIRS
                                                .iter()
                                                .map(|&(dx, dy)| g.eco_of(q.offset(dx, dy)))
                                                .collect();
                                            eprintln!(
                                                "        stone {q:?} r {r:#x} flags {:#x} deco {} eco {} neigh {neco:?} bld-eco {eco} ring {}",
                                                g.world.flags[i],
                                                g.world.deco[i],
                                                g.eco_of(q),
                                                s.ring
                                            );
                                        }
                                    }
                                }
                            }
                            if let Some(s) = &x.site {
                                eprintln!(
                                    "      site {} type {} stage {} level {}/{} work {}/{} consumed {:?} working {}",
                                    e.id,
                                    x.btype,
                                    s.stage,
                                    s.level_left,
                                    s.level_total,
                                    s.work_done,
                                    s.work_total,
                                    s.consumed,
                                    x.working
                                );
                            }
                        }
                    }
                }
                if let Some(m) = &pa.mil {
                    eprintln!(
                        "    squads {:?} attack state {} attacks {}",
                        m.squads
                            .iter()
                            .map(|s| (s.kind, s.members.len()))
                            .collect::<Vec<_>>(),
                        m.attack.state,
                        m.attacks
                    );
                }
            }
        }
    }
}


/// A steered AI: other wishes change what it does, and without its advantages it knows only
/// what its people have seen.
#[test]
fn steering() {
    use wusel_game::ai::steer::{Steer, dial};
    let Some(g) = game(RUSH) else { return };
    let steer = |fair: i32, wants: &[(u16, u16)]| Command::SteerAi {
        player: 1,
        level: 2,
        steer: Steer { vars: vec![(0, 0), (200, 5)], dials: vec![(dial::FAIR, fair), (dial::SITES, 999), (77, 1)], wants: wants.to_vec() },
    };
    let run = |command: Command, ticks: u32| {
        let mut g = g.clone();
        g.step(&[(1, Command::SteerAi { player: 1, level: 3, steer: Steer::default() }), (1, Command::AiAttack { player: 1, target: 0, squads: 5 })]);
        assert_eq!(g.ai_level(1), 0, "a player may not");
        g.step(&[(0, command)]);
        for _ in 0..ticks {
            g.step(&[]);
        }
        g
    };
    let own = run(Command::SetAi { player: 1, level: 2 }, 6000);
    // big tower and healer: the AI never builds them by itself
    let told = run(steer(0, &[(47, 1), (27, 1), (9999, 3)]), 6000);
    let has = |g: &Game, t: u16| g.ai.players[0].census.count(t);
    assert_eq!((has(&own, 47), has(&own, 27)), (0, 0));
    assert!(has(&told, 47) + has(&told, 27) >= 1, "it does what it is told");
    let s = told.ai.players[0].steer.clone().unwrap();
    assert_eq!((s.vars, s.dials, s.wants), (vec![(0, 0)], vec![(dial::FAIR, 0), (dial::SITES, 40)], vec![(47, 1), (27, 1)]), "inside the limits");

    let blind = run(steer(7, &[]), 3000);
    let ai = &blind.ai.players[0];
    let seen = ai.seen.iter().filter(|s| **s).count();
    assert!(ai.blind() && seen > 4 && seen < ai.seen.len() * 3 / 4, "{seen} of {}", ai.seen.len());
    let off = &ai.mil.as_ref().unwrap().off;
    assert!(off.values().all(|o| ai.has_seen(&blind, wusel_game::ai::sq_of(o.pos))), "it aims at what nobody has seen");
    let (mut on, mut same) = (blind.clone(), blind);
    on.step(&[(0, Command::AiAttack { player: 1, target: 0, squads: 5 })]);
    same.step(&[]);
    assert_eq!(on.ai.players[0].is_attacking(), !off_is_empty(&same), "an attack needs somebody it knows");
    // the seat goes back to people
    on.step(&[(0, Command::SetAi { player: 1, level: 0 })]);
    assert!(on.ai.players[0].steer.is_none() && on.ai.players[0].seen.is_empty());
}

/// What it never builds by itself finds a place as well: whoever makes ammunition, and all that
/// the drink needs.
#[test]
fn it_brews_and_makes_ammunition_when_told() {
    use wusel_game::ai::steer::Steer;
    let Some(mut g) = game(RUSH) else { return };
    let brewing: &[u16] = match g.tribe_of(1) {
        0 => &[35],
        1 => &[38, 39],
        2 => &[36, 37],
        _ => &[82, 81],
    };
    let wants: Vec<(u16, u16)> = brewing.iter().chain(&[28]).map(|&t| (t, 1)).collect();
    g.step(&[(0, Command::SteerAi { player: 1, level: 2, steer: Steer { wants: wants.clone(), ..Steer::default() } })]);
    let missing = |g: &Game| wants.iter().map(|w| w.0).filter(|&t| g.ai.players[0].census.count(t) == 0).collect::<Vec<_>>();
    for _ in 0..12_000 {
        g.step(&[]);
        if g.tick % 100 == 0 && missing(&g).is_empty() {
            return;
        }
    }
    panic!("without {:?}", missing(&g));
}

/// Little land and few places for towers, few goods to begin with: where the original's computer
/// players soon stand still, sturdy ones go on. (The two maps where the difference is largest; two
/// more with `WUSEL_DEEP=1`.)
#[test]
fn sturdy_computers_go_on() {
    let Some(d) = install::find() else { return };
    let after = |map: &str, sturdy: bool| {
        let map = MapFile::open(&d.join(format!("Map/Multiplayer/{map}.map"))).unwrap();
        let mut setup = wusel_game::script::GameSetup::from_map(&map);
        setup.start_resources = 2;
        for (n, s) in setup.slots.iter_mut().enumerate() {
            *s = wusel_game::script::Slot { team: if n < 2 { n as u8 + 1 } else { 0 }, kind: if n < 2 { 2 } else { 0 } };
        }
        let mut g = Game::from_map_with(&map, rules(), setup).unwrap();
        (g.tweaks.make_way, g.tweaks.sturdy_computers) = (sturdy, sturdy);
        (0..40 * 60_000 / 71).for_each(|_| g.step(&[]));
        [1, 2].map(|p| (land(&g, p) / 9, finished(&g, p)))
    };
    let maps: &[&str] = if std::env::var_os("WUSEL_DEEP").is_some() { &["Orbit", "Eris", "Arena", "Dollar"] } else { &["Orbit", "Eris"] };
    let (mut original, mut sturdy) = (0, 0);
    for map in maps {
        let after = &after;
        let (a, b) = std::thread::scope(|s| {
            let b = s.spawn(move || after(map, true));
            (after(map, false), b.join().unwrap())
        });
        eprintln!("{map}: (land, buildings) original {a:?}, sturdy {b:?}");
        original += a.iter().map(|x| x.0).sum::<usize>();
        sturdy += b.iter().map(|x| x.0).sum::<usize>();
    }
    assert!(sturdy * 10 > original * 13, "land: original {original}, sturdy {sturdy}");
}

/// What a town of a computer player builds beyond all it was asked for costs it nothing of that.
#[test]
fn growing_takes_nothing_from_a_town() {
    use wusel_game::ai::steer::{Steer, dial};
    let Some(g) = game(RUSH) else { return };
    let after = |growth: i32| {
        let mut g = g.clone();
        // (nobody else plays, and it is not to look for somebody to fight)
        g.step(&[(0, Command::SteerAi { player: 1, level: 3, steer: Steer { vars: vec![(0, 0)], dials: vec![(dial::GROWTH, growth)], wants: Vec::new() } })]);
        (0..90 * 60_000 / 71).for_each(|_| g.step(&[]));
        eprintln!("growth {growth}: {}", summary(&g, 1));
        let houses = g.entities.iter().filter(|e| e.alive && e.owner == 1);
        houses.filter(|e| matches!(&e.kind, Kind::Building(b) if b.site.is_none() && !matches!(b.btype, 46 | 47))).count()
    };
    let after = &after;
    let (still, grown) = std::thread::scope(|s| {
        let grown = s.spawn(move || after(100));
        (after(0), grown.join().unwrap())
    });
    // (what comes on top begins when all that was asked for stands: after an hour and a half that is little)
    assert!(still > 60 && grown * 20 >= still * 19, "houses: {still} without, {grown} with growth");
}

/// Whoever hurts a sturdy computer player is attacked at once, also by a peaceful one if he goes on
/// and on; not without the option, not in peace, and not by one that plays as the original's.
#[test]
fn who_provokes_a_computer_player_is_attacked() {
    #[derive(Clone, Copy, PartialEq)]
    enum Who {
        Usual,
        Peaceful,
        Classic,
        Patient,
    }
    // minutes until its first attack
    let begins = |who: Who, hits: u32| -> Option<Option<u32>> {
        let mut g = game(RUSH)?;
        (g.tweaks.make_way, g.tweaks.sturdy_computers, g.tweaks.never_provoked) = (true, true, who == Who::Patient);
        if who == Who::Peaceful {
            g.set_ai_temper(1, false);
        }
        g.set_ai_classic(1, who == Who::Classic);
        arm(&mut g, 1, 30);
        g.set_ai(1, 2);
        g.step(&[]);
        let soldiers: Vec<_> = g.entities.iter().filter(|e| e.alive && e.owner == 1 && matches!(&e.kind, Kind::Settler(s) if s.stype == 29)).map(|e| e.id).collect();
        (0..hits as usize).for_each(|k| g.decrease(soldiers[k % soldiers.len()], 1, 2));
        let attacks = |g: &Game| g.ai.players[0].mil.as_ref().is_some_and(|m| m.attacks > 0);
        Some((0..15 * 840).find(|_| {
            g.step(&[]);
            attacks(&g)
        }).map(|t| t / 840))
    };
    let Some(usual) = begins(Who::Usual, 60) else { return };
    let all: Vec<_> = std::thread::scope(|s| {
        let others = [(Who::Usual, 5), (Who::Peaceful, 60), (Who::Peaceful, 300), (Who::Classic, 300), (Who::Patient, 300)];
        let others: Vec<_> = others.into_iter().map(|(who, hits)| s.spawn(move || begins(who, hits).unwrap())).collect();
        others.into_iter().map(|t| t.join().unwrap()).collect()
    });
    eprintln!("first attack after {usual:?} minutes; {all:?}");
    assert!(usual.is_some() && all[2].is_some(), "nobody fights back");
    assert_eq!([all[0], all[1], all[3], all[4]], [None; 4]);
}

/// Each of the three levels has soldiers of its own: with gold for them nobody of a lower one is
/// trained, and when it is used up the weapons wait for more. The original's trains whoever comes.
#[test]
fn every_level_trains_its_own_soldiers() {
    let trains = |level: u8, classic: bool| -> Option<[usize; 3]> {
        let mut g = game(RUSH)?;
        (g.tweaks.make_way, g.tweaks.sturdy_computers) = (true, true);
        g.set_ai_classic(1, classic);
        let barracks = arm(&mut g, 1, 12);
        let start = g.players[0].start;
        let at = Spiral::get().up_to(40).iter().map(|e| start.offset(e.dx.into(), e.dy.into())).find(|&c| g.check_build(1, 19, c).is_some()).expect("a place for a smelter");
        g.place_finished_building(1, 19, at).unwrap();
        // (the map's script gives everybody two in the first moment)
        g.step(&[]);
        g.set_ai(1, level);
        let soldiers = |g: &Game| {
            let of = |stype: u16| g.entities.iter().filter(|e| e.alive && e.owner == 1 && matches!(&e.kind, Kind::Settler(s) if s.stype == stype)).count();
            [0, 1, 2].map(|l| of(29 + l) + of(32 + l))
        };
        let before = soldiers(&g);
        for _ in 0..8 * 14 {
            // (as long as there is gold: with an enemy near it takes whoever it can get)
            for pid in g.entities.building(barracks).unwrap().piles.clone() {
                let pile = g.entities.pile_mut(pid).unwrap();
                if pile.good == wusel_game::ids::good::GOLDBAR {
                    pile.amount = 8;
                }
            }
            (0..60).for_each(|_| g.step(&[]));
        }
        let now = soldiers(&g);
        Some([0, 1, 2].map(|l| now[l].saturating_sub(before[l])))
    };
    let Some(easy) = trains(1, false) else { return };
    let [normal, hard, original] = std::thread::scope(|s| {
        [(2, false), (3, false), (3, true)].map(|(level, classic)| s.spawn(move || trains(level, classic).unwrap())).map(|t| t.join().unwrap())
    });
    eprintln!("trained: easy {easy:?}, normal {normal:?}, hard {hard:?}, original {original:?}");
    assert!(easy[0] > 2 * (easy[1] + easy[2]) && easy[2] == 0, "easy: {easy:?}");
    assert!(normal[0] == 0 && normal[1] > normal[2], "normal: {normal:?}");
    assert!(hard[0] + hard[1] == 0 && hard[2] >= 3, "hard: {hard:?}");
    assert!(original[0] > 0, "the original's: {original:?}");
}

/// Computer players of a savegame from before they had a plan of their town, soldiers of their own level
/// and patience (format 14) go on with all that: an hour later both have more of everything.
#[test]
fn computer_players_of_old_savegames_go_on() {
    use wusel_game::save_layout::{HISTORY, upgrade};
    let Some(mut g) = game("Map/Multiplayer/Eris.map") else { return };
    (g.tweaks.make_way, g.tweaks.sturdy_computers, g.tweaks.agreed.peace) = (true, true, 200);
    g.set_ai(1, 3);
    g.set_ai(2, 2);
    (0..35 * 840).for_each(|_| g.step(&[]));
    // as that version wrote it
    let old = HISTORY.layouts.iter().find(|l| l.format == 14).unwrap().registry();
    let old = HISTORY.convert(&bincode::serialize(&g).unwrap(), &HISTORY.current().registry(), &old).unwrap();
    let mut h: Game = bincode::deserialize(&HISTORY.migrate(&old, 14).unwrap().1).unwrap();
    upgrade(&mut h, 14);
    h.rebuild_derived(rules());
    let has = |g: &Game| [1u8, 2].map(|p| [land(g, p), finished(g, p), g.mil.players[usize::from(p) - 1].soldiers_produced as usize]);
    let before = has(&h);
    assert_eq!(before, has(&g));
    (0..60 * 840).for_each(|_| h.step(&[]));
    let after = has(&h);
    eprintln!("land, buildings, soldiers: {before:?}, an hour later {after:?}");
    assert!(before.iter().flatten().zip(after.iter().flatten()).all(|(b, a)| a > b));
}

/// Fields of a player that do not touch most of the land.
fn lone_fields(g: &Game, p: u8) -> usize {
    let mut seen = vec![false; g.world.cells()];
    let mut parts = Vec::new();
    for i in 0..g.world.cells() {
        let (mut todo, mut n) = (vec![i], 0);
        while let Some(i) = todo.pop() {
            if g.world.owner[i] != p || std::mem::replace(&mut seen[i], true) {
                continue;
            }
            n += 1;
            let at = g.world.pos(i);
            todo.extend(wusel_game::grid::DIRS.iter().map(|d| at.offset(d.0, d.1)).filter(|c| g.world.inside(*c)).map(|c| g.world.idx(c)));
        }
        parts.push(n);
    }
    parts.iter().sum::<usize>() - parts.iter().max().unwrap_or(&0)
}

/// The pioneers of a hard one go to nobody's land together, never more of them than it has
/// carriers for, and what they take is one with its land.
#[test]
fn pioneers_go_out_in_groups() {
    use wusel_game::specialists::PIONEER;
    let Some(mut g) = game(RUSH) else { return };
    (g.tweaks.make_way, g.tweaks.sturdy_computers) = (true, true);
    g.step(&[(0, Command::SetAi { player: 1, level: 3 })]);
    let (mut together, mut after) = (0, 0);
    for _ in 0..50 * 6 {
        (0..10_000 / 71).for_each(|_| g.step(&[]));
        let at: Vec<Pos> = g.entities.iter().filter(|e| e.alive && e.owner == 1 && matches!(&e.kind, Kind::Settler(s) if s.stype == PIONEER)).map(|e| e.pos).collect();
        assert!(at.len() <= 21, "{} pioneers", at.len());
        together = together.max(at.iter().map(|a| at.iter().filter(|b| a.dist(**b) < 24).count()).max().unwrap_or(0));
        after += i32::from(together >= 4);
        if after > 60 {
            let (alone, all) = (lone_fields(&g, 1), land(&g, 1));
            eprintln!("{alone} fields of {all} alone");
            assert!(alone * 50 <= all, "{alone} fields of {all} alone");
            return;
        }
    }
    panic!("at most {together} pioneers together");
}

/// Houses bring their people once. A sturdy computer player that is short of people pulls an empty
/// one down and builds the next one on the same ground; the original's lets them stand.
#[test]
fn empty_houses_are_renewed() {
    const HOUSE: u16 = 41;
    let renewed = |sturdy: bool| {
        let mut g = game(RUSH)?;
        (g.tweaks.make_way, g.tweaks.sturdy_computers) = (sturdy, sturdy);
        g.step(&[(0, Command::SetAi { player: 1, level: 3 })]);
        let base = g.entities.iter().find(|e| e.alive && e.owner == 1 && matches!(&e.kind, Kind::Building(_))).unwrap().pos;
        let mut old = Vec::new();
        for _ in 0..3 {
            let free = Spiral::get().entries.iter().map(|e| base.offset(e.dx.into(), e.dy.into())).find(|c| g.world.inside(*c) && g.check_build(1, HOUSE, *c).is_some()).expect("room for a house");
            let id = g.place_finished_building(1, HOUSE, free).unwrap();
            g.entities.building_mut(id).unwrap().to_release = 0;
            old.push((id, free));
        }
        let is_new = |g: &Game| {
            let house = |e: &&wusel_game::entity::Entity| e.alive && e.owner == 1 && matches!(&e.kind, Kind::Building(b) if matches!(b.btype, 40..=42)) && !old.iter().any(|o| o.0 == e.id);
            g.entities.iter().filter(house).any(|e| old.iter().any(|o| o.1 == e.pos))
        };
        Some((0..20 * 60_000 / 71).any(|_| {
            g.step(&[]);
            is_new(&g)
        }))
    };
    let Some(sturdy) = renewed(true) else { return };
    assert_eq!((sturdy, renewed(false)), (true, Some(false)));
}

/// A computer player tears down small towers whose land others hold as well, away from everybody else, and
/// loses no land by it.
#[test]
fn towers_nobody_needs_are_torn_down() {
    use wusel_game::entity::Id;
    const TOWER: u16 = 46;
    let Some(mut g) = game(RUSH) else { return };
    (g.tweaks.make_way, g.tweaks.sturdy_computers) = (true, true);
    g.step(&[(0, Command::SetAi { player: 1, level: 3 })]);
    let towers = |g: &Game| -> Vec<(Id, Pos)> {
        let tower = |id: &Id| g.entities.building(*id).is_some_and(|b| b.btype == TOWER && b.site.is_none());
        g.entities.iter().filter(|e| e.alive && e.owner == 1 && tower(&e.id)).map(|e| (e.id, e.pos)).collect()
    };
    let (mut before, mut had, mut gone) = (towers(&g), land(&g, 1), 0);
    for minute in 0..60 {
        (0..60_000 / 71).for_each(|_| g.step(&[]));
        let (now, has) = (towers(&g), land(&g, 1));
        let lost: Vec<Pos> = before.iter().filter(|t| !now.contains(t)).map(|t| t.1).collect();
        assert!(lost.is_empty() || has >= had, "minute {minute}: {had} fields before, {has} without the towers at {lost:?}");
        if minute == 30 {
            // others all around one far from the enemy: now nobody needs it any more
            let (base, enemy) = (g.players[0].start, g.players[1].start);
            let far = now.iter().map(|t| t.1).filter(|t| t.dist(base) > 20).max_by_key(|t| t.dist(enemy)).expect("a tower");
            for (dx, dy) in wusel_game::grid::DIRS {
                let there = far.offset(14 * dx, 14 * dy);
                let Some(at) = Spiral::get().up_to(8).iter().map(|e| there.offset(e.dx.into(), e.dy.into())).find(|&c| g.check_build(1, TOWER, c).is_some()) else { continue };
                let id = g.place_finished_building(1, TOWER, at).unwrap();
                assert!(g.ensure_tower(id));
                g.add_soldier_to_start_tower(id, 29);
            }
        }
        for at in lost {
            let foreign = |c: Pos| g.world.inside(c) && !matches!(g.world.owner_at(c), 0 | 1);
            assert!(!Spiral::get().up_to(37).iter().any(|e| foreign(at.offset(e.dx.into(), e.dy.into()))), "minute {minute}: a tower at the border, {at:?}");
            gone += 1;
        }
        (before, had) = if minute == 30 { (towers(&g), land(&g, 1)) } else { (now, has) };
    }
    // (how far it is from each to the next one and to the border)
    let border = |at: Pos| Spiral::get().entries.iter().map(|e| at.offset(e.dx.into(), e.dy.into())).find(|c| g.world.inside(*c) && !g.world.blocked(*c) && g.world.owner_at(*c) != 1).map_or(0, |c| c.dist(at));
    let next = |t: &(Id, Pos)| before.iter().filter(|o| o.0 != t.0).map(|o| o.1.dist(t.1)).min().unwrap_or(0);
    let left: Vec<(i32, i32)> = before.iter().map(|t| (next(t), border(t.1))).collect();
    eprintln!("{gone} torn down, {} left: {left:?}", before.len());
    assert!(gone > 0 && before.len() >= 3);
}

fn off_is_empty(g: &Game) -> bool {
    g.ai.players[0].mil.as_ref().is_none_or(|m| m.off.is_empty())
}
