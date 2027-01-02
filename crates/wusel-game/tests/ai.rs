//! Computer players on real maps; the tests skip silently when the game
//! data is not installed.

use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Kind, PileRole};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::idle::Idle;
use wusel_game::rng::Rand16;
use wusel_game::script::{GameSetup, Slot};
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
    let map = MapFile::open(&d.join(map)).inspect_err(|e| eprintln!("skipped: {map}: {e}")).ok()?;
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

/// A waterworks works where there is water: its area goes to a river that is near enough, and
/// without any it is given up.
#[test]
fn no_waterworks_without_water() {
    const WATERWORKS: u16 = 5;
    const RIVER: u8 = 0x60;
    let Some(mut g) = game(RUSH) else { return };
    g.tweaks.sturdy_computers = true;
    let around = |at: Pos, reach: usize| Spiral::get().up_to(reach).iter().map(move |e| at.offset(e.dx.into(), e.dy.into()));
    let at = around(g.players[0].start, 40).find(|&c| g.check_build(1, WATERWORKS, c).is_some()).expect("a place");
    let id = g.place_finished_building(1, WATERWORKS, at).unwrap();
    // no river but one field of it, as far away as there is land
    (0..g.world.cells()).filter(|&i| g.world.ground[i] >> 4 == 6).collect::<Vec<_>>().into_iter().for_each(|i| g.world.ground[i] = 0x10);
    let eco = g.entity_eco(id);
    let river = around(at, 39).filter(|&c| g.world.inside(c) && g.eco_of(c) == eco).last().expect("land around it");
    let field = g.world.idx(river);
    g.world.ground[field] = RIVER;
    g.step(&[(0, Command::SetAi { player: 1, level: 1 })]);
    let area = |g: &Game| g.entities.building(id).map(|b| at.offset(b.work_center.0, b.work_center.1));
    let first = area(&g).unwrap();
    let moved = (0..2_500).any(|_| {
        g.step(&[]);
        area(&g).expect("given up too early") == river
    });
    assert!(moved, "it stands at {at:?}, looks around {first:?}, and the river is at {river:?}");
    g.world.ground[field] = 0x10;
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

/// Whoever follows a plan has nothing beside it but towers and houses for its people; and what it builds when the
/// plan is done is its own choice again.
#[test]
fn it_builds_only_what_the_plan_says() {
    use wusel_game::ai::steer::{Steer, dial};
    let Some(mut g) = game(RUSH) else { return };
    let kinds = |g: &Game| -> Vec<u16> {
        let mut all: Vec<u16> = g.entities.iter().filter(|e| e.alive && e.owner == 1).filter_map(|e| if let Kind::Building(b) = &e.kind { Some(b.btype) } else { None }).collect();
        all.sort_unstable();
        all.dedup();
        // (houses and towers; a mine for stones when the rocks are used up)
        all.retain(|t| !matches!(t, 14 | 40..=42 | 46 | 47));
        all
    };
    let before = kinds(&g);
    let wants: Vec<(u16, u16)> = vec![(1, 4), (2, 2), (3, 2), (4, 2), (11, 1)];
    let told = |plan: i32| Command::SteerAi { player: 1, level: 3, steer: Steer { vars: vec![(0, 0)], dials: vec![(dial::PLAN, plan)], wants: wants.clone() } };
    g.step(&[(0, told(dial::ONLY_WANTS))]);
    (0..25 * 840).for_each(|_| g.step(&[]));
    let more: Vec<u16> = kinds(&g).into_iter().filter(|t| !before.contains(t) && wants.iter().all(|w| w.0 != *t)).collect();
    assert!(more.is_empty(), "nobody asked for {more:?}");
    // (a stonecutter whose rocks are used up goes, the next one may still be a building site, or a mine for stones
    // stands in its place)
    let is = |b: u16, t: u16| b == t || (t, b) == (4, 14);
    let there = |g: &Game, t: u16| g.entities.iter().filter(|e| e.alive && e.owner == 1 && g.entities.building(e.id).is_some_and(|b| is(b.btype, t))).count();
    assert!(wants.iter().all(|w| there(&g, w.0) >= usize::from(w.1)), "{}", summary(&g, 1));
    g.step(&[(0, told(dial::AS_USUAL))]);
    (0..15 * 840).for_each(|_| g.step(&[]));
    let more = kinds(&g).into_iter().filter(|t| !before.contains(t) && wants.iter().all(|w| w.0 != *t)).count();
    assert!(more > 2, "it goes on by itself: {}", summary(&g, 1));
}

/// Little land and few places for towers, few goods to begin with: where the original's computer
/// players soon stand still, sturdy ones go on. (The two maps where the difference is largest; two
/// more with `WUSEL_DEEP=1`.)
#[test]
fn sturdy_computers_go_on() {
    let Some(d) = install::find() else { return };
    let after = |map: &str, sturdy: bool| {
        let map = MapFile::open(&d.join(format!("Map/Multiplayer/{map}.map"))).unwrap();
        let mut setup = GameSetup::from_map(&map);
        setup.start_resources = 2;
        for (n, s) in setup.slots.iter_mut().enumerate() {
            *s = Slot { team: if n < 2 { n as u8 + 1 } else { 0 }, kind: if n < 2 { 2 } else { 0 } };
        }
        let mut g = Game::from_map_with(&map, rules(), setup).unwrap();
        (g.tweaks.make_way, g.tweaks.sturdy_computers) = (sturdy, sturdy);
        (0..40 * 840).for_each(|_| g.step(&[]));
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
        // (on Orbit there is no room for another tower on the first land: only pioneers help)
        assert!(b.iter().all(|x| x.1 >= 12), "{map}: stuck {b:?}");
        original += a.iter().map(|x| x.0).sum::<usize>();
        sturdy += b.iter().map(|x| x.0).sum::<usize>();
    }
    assert!(sturdy * 10 > original * 13, "land: original {original}, sturdy {sturdy}");
}

/// A building of player 1, finished or not.
fn has(g: &Game, btype: u16) -> bool {
    g.entities.iter().any(|e| e.alive && e.owner == 1 && matches!(&e.kind, Kind::Building(b) if b.btype == btype))
}

/// A finished house of player 1 somewhere near its first tower.
fn give(g: &mut Game, btype: u16) {
    let start = g.players[0].start;
    let at = Spiral::get().up_to(40).iter().map(|e| start.offset(e.dx.into(), e.dy.into())).find(|c| g.check_build(1, btype, *c).is_some());
    g.place_finished_building(1, btype, at.expect("room for a house")).unwrap();
}

/// How many pioneers and geologists player 1 has.
fn specialists(g: &Game) -> [usize; 2] {
    use wusel_game::specialists::{GEOLOGIST, PIONEER};
    [PIONEER, GEOLOGIST].map(|t| g.entities.iter().filter(|e| e.alive && e.owner == 1 && matches!(&e.kind, Kind::Settler(s) if s.stype == t)).count())
}

/// Easy and normal ones with shovels and hammers to spare call pioneers, a handful of them, and geologists, and send them out; the
/// original's (without `sturdy_computers`) call nobody, and stand still where no tower finds a place.
#[test]
fn easy_and_normal_send_out_their_specialists() {
    use wusel_game::entity::Id;
    use wusel_game::ids::{building as b, good};
    use wusel_game::specialists::{GEOLOGIST, PIONEER};
    // the most at once within half an hour, and how many of them were under way at once
    let most = |level: u8, sturdy: bool| {
        let mut g = game(RUSH)?;
        (g.tweaks.make_way, g.tweaks.sturdy_computers) = (true, sturdy);
        let start = g.players[0].start;
        // (without those it begins with: it is to call its own)
        let begun_with = g.entities.iter().filter(|e| e.alive && e.owner == 1 && matches!(&e.kind, Kind::Settler(s) if [PIONEER, GEOLOGIST].contains(&s.stype)));
        let (begun_with, stood): (Vec<Id>, Vec<Pos>) = begun_with.map(|e| (e.id, e.pos)).unzip();
        g.step(&[(0, Command::DismissSpecialists { player: 1, ids: begun_with })]);
        assert_eq!(specialists(&g), [0; 2]);
        give(&mut g, b::TOOLSMITH);
        // a mountain of its own that one can walk to from where they stood (the start is under its castle), for the geologists
        let sector = |g: &Game, c: Pos| g.tiling().sector(&g.world, c);
        let walks = |g: &Game, c: Pos| sector(g, c) > 0 && stood.iter().any(|p| sector(g, *p) == sector(g, c));
        let near = Spiral::get().entries.iter().map(|e| start.offset(e.dx.into(), e.dy.into())).filter(|c| g.world.inside(*c) && g.world.ground[g.world.idx(*c)] >> 4 == 2 && !g.world.blocked(*c) && walks(&g, *c));
        let near: Vec<Pos> = near.step_by(20).collect();
        // (so wide that they find a place to look at: they try five in a square of the map)
        near.into_iter().find(|&c| g.put_land(1, c, 12) && g.world.owner_at(c) == 1).expect("a mountain");
        [good::SHOVEL, good::HAMMER].into_iter().for_each(|k| g.drop_goods(start, k, 16));
        g.step(&[(0, Command::SetAi { player: 1, level })]);
        let (mut most, mut out) = ([0; 2], [0; 2]);
        for _ in 0..30 * 84 {
            (0..10).for_each(|_| g.step(&[]));
            let now = specialists(&g);
            let under_way = [PIONEER, GEOLOGIST].map(|t| g.specialists.units.keys().filter(|id| g.entities.get(**id).is_some_and(|e| e.alive && e.owner == 1) && g.entities.settler(**id).is_some_and(|s| s.stype == t)).count());
            most = std::array::from_fn(|k| now[k].max(most[k]));
            out = std::array::from_fn(|k| under_way[k].max(out[k]));
        }
        Some((most, out))
    };
    let Some(easy) = most(1, true) else { return };
    let (normal, original) = (most(2, true).unwrap(), most(2, false).unwrap());
    eprintln!("(pioneers, geologists), (those under way): easy {easy:?}, normal {normal:?}, as the original's {original:?}");
    assert_eq!(original, ([0; 2], [0; 2]));
    for (who, (most, out), geologists) in [("easy", easy, 1), ("normal", normal, 2)] {
        assert!((1..=5).contains(&most[0]) && (1..=geologists).contains(&most[1]), "{who} has {most:?}");
        assert!(out.iter().all(|n| *n > 0), "{who} sends out {out:?} of {most:?}");
    }
}

/// Without a mountain to look at easy and normal ones let go of the geologists they have too many of, not of all.
#[test]
fn easy_and_normal_keep_some_of_their_geologists() {
    let after = |level: u8| {
        let mut g = game(RUSH)?;
        (g.tweaks.make_way, g.tweaks.sturdy_computers) = (true, true);
        assert!(specialists(&g)[1] > 2, "it begins with {:?}", specialists(&g));
        g.step(&[(0, Command::SetAi { player: 1, level })]);
        (0..2 * 840).for_each(|_| g.step(&[]));
        Some(specialists(&g)[1])
    };
    let Some(easy) = after(1) else { return };
    assert_eq!((easy, after(2).unwrap()), (1, 2));
}

/// The miners of an easy one eat. With mines and nothing to eat there is no iron, so no weaponsmith, and it waited for him with its bakery:
/// for ever.
#[test]
fn hungry_mines_get_their_bread_before_there_is_a_weaponsmith() {
    use wusel_game::ids::{building as b, good};
    let Some(mut g) = game(RUSH) else { return };
    (g.tweaks.make_way, g.tweaks.sturdy_computers) = (true, true);
    let start = g.players[0].start;
    // the nearest mountain is its own, with a mine on it
    let near = Spiral::get().entries.iter().map(|e| start.offset(e.dx.into(), e.dy.into())).filter(|c| g.world.inside(*c) && g.world.ground[g.world.idx(*c)] >> 4 == 2);
    let mountain: Vec<Pos> = near.step_by(20).collect();
    let at = mountain.into_iter().find(|&c| g.put_land(1, c, 6) && g.check_build(1, b::COALMINE, c).is_some()).expect("a mountain");
    g.place_finished_building(1, b::COALMINE, at).unwrap();
    [b::GRAINFARM, b::MILL].into_iter().for_each(|t| give(&mut g, t));
    let food = g.entities.iter().filter(|e| matches!(&e.kind, Kind::Pile(p) if [good::FISH, good::MEAT, good::BREAD].contains(&p.good))).map(|e| e.id).collect::<Vec<_>>();
    food.into_iter().for_each(|id| g.remove_pile(id));
    [good::BOARD, good::STONE].into_iter().for_each(|k| g.drop_goods(start, k, 48));
    g.step(&[(0, Command::SetAi { player: 1, level: 1 })]);
    let begun = (0..40 * 840).any(|_| {
        g.step(&[]);
        has(&g, b::BAKERY)
    });
    assert!(begun && running(&g, 1, b::WEAPONSMITH) == 0, "no bakery: {}", summary(&g, 1));
}

/// Who has no pickaxe left for his first mines makes one of the iron he begins with: without a mine there is no iron, and so never a
/// smelter, which a toolsmith waited for.
#[test]
fn without_a_pickaxe_the_toolsmith_comes_first() {
    use wusel_game::ids::{building as b, good};
    let Some(mut g) = game(RUSH) else { return };
    (g.tweaks.make_way, g.tweaks.sturdy_computers) = (true, true);
    let start = g.players[0].start;
    let miner = g.building_info(g.tribe_of(1), b::COALMINE).unwrap().inhabitant;
    let goes = |e: &wusel_game::entity::Entity| match &e.kind {
        Kind::Pile(p) => p.good == good::PICKAXE,
        Kind::Settler(s) => e.owner == 1 && i32::from(s.stype) == miner,
        _ => false,
    };
    for id in g.entities.iter().filter(|e| e.alive && goes(e)).map(|e| e.id).collect::<Vec<_>>() {
        if g.entities.pile(id).is_some() { g.remove_pile(id) } else { g.kill_entity(id, 0) }
    }
    for (k, n) in [(good::ROD, 1), (good::HAMMER, 4), (good::IRONBAR, 3), (good::COAL, 3), (good::BOARD, 32), (good::STONE, 32)] {
        g.drop_goods(start, k, n);
    }
    g.step(&[(0, Command::SetAi { player: 1, level: 2 })]);
    let smith = (0..30 * 840).any(|_| {
        g.step(&[]);
        running(&g, 1, b::TOOLSMITH) > 0
    });
    assert!(smith && !has(&g, b::SMELTIRON), "no toolsmith: {}", summary(&g, 1));
    let pickaxe = (0..10 * 840).any(|_| {
        g.step(&[]);
        g.entities.iter().any(|e| e.alive && matches!(&e.kind, Kind::Pile(p) if p.good == good::PICKAXE && p.amount > 0)) || has(&g, b::COALMINE) || has(&g, b::IRONMINE)
    });
    assert!(pickaxe, "he makes something else first");
}

/// A site without a way to it lies there for ever, and a town waits for it. Easy and normal ones give it up, after ten minutes however
/// large the town is by then; the original's do not.
#[test]
fn a_site_nobody_can_reach_is_given_up() {
    const WOODCUTTER: u16 = 1;
    let gone = |sturdy: bool| {
        let mut g = game(RUSH)?;
        (g.tweaks.make_way, g.tweaks.sturdy_computers) = (sturdy, sturdy);
        let start = g.players[0].start;
        // (a piece of land far from the town)
        let far = (0..g.world.cells()).step_by(7).map(|i| g.world.pos(i)).filter(|c| g.world.owner_at(*c) == 0 && c.dist(start) > 90).collect::<Vec<_>>();
        let site = far.into_iter().find_map(|c| if g.put_land(1, c, 8) { g.place_site(1, WOODCUTTER, c) } else { None }).expect("a site far away");
        let uid = g.entities.get(site).unwrap().uid;
        g.step(&[(0, Command::SetAi { player: 1, level: 2 })]);
        Some((0..40 * 840).position(|_| {
            g.step(&[]);
            g.entities.get(site).is_none_or(|e| !e.alive || e.uid != uid)
        }))
    };
    let (Some(sturdy), Some(original)) = (gone(true), gone(false)) else { return };
    let minute = sturdy.map(|tick| tick / 840);
    assert!(minute.is_some_and(|m| (9..=15).contains(&m)) && original.is_none(), "given up in minute {minute:?}, the original's {original:?}");
}

/// Without room for a barracks there are no soldiers, and without them no tower that brings room: it says so, and looks for land.
#[test]
fn no_room_for_the_first_barracks_is_noticed() {
    use wusel_game::ids::building::WEAPONSMITH;
    const BARRACKS: u16 = 24;
    let Some(mut g) = game(RUSH) else { return };
    (g.tweaks.make_way, g.tweaks.sturdy_computers) = (true, true);
    give(&mut g, WEAPONSMITH);
    // (nothing big fits where nobody may build on every fourth field)
    for i in (0..g.world.cells()).filter(|i| g.world.owner[*i] == 1).collect::<Vec<_>>() {
        let c = g.world.pos(i);
        if c.x % 4 == 0 && c.y % 4 == 0 {
            g.world.flags[i] |= wusel_game::world::flag::REPELLING;
        }
    }
    g.step(&[(0, Command::SetAi { player: 1, level: 2 })]);
    let noticed = (0..20 * 840).any(|_| {
        g.step(&[]);
        g.ai.players[0].without_place().any(|t| t == BARRACKS)
    });
    assert!(noticed || has(&g, BARRACKS), "it waits for room: {}", summary(&g, 1));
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
        (0..90 * 840).for_each(|_| g.step(&[]));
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

/// The hard one has soldiers of its own: with gold for them nobody of a lower level is trained, and when it is used up the
/// weapons wait for more. The original's trains whoever comes, and so do easy and normal, which play as it does.
#[test]
fn the_hard_one_trains_its_own_soldiers() {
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
        for _ in 0..8 * 840 {
            // (as long as there is gold, at every moment: with an enemy near it takes whoever it can get)
            for pid in g.entities.building(barracks).unwrap().piles.clone() {
                let pile = g.entities.pile_mut(pid).unwrap();
                if pile.good == wusel_game::ids::good::GOLDBAR {
                    pile.amount = 8;
                }
            }
            g.step(&[]);
        }
        let now = soldiers(&g);
        // (as many carriers stay as the town has buildings)
        let carriers = g.entities.iter().filter(|e| e.alive && e.owner == 1 && matches!(&e.kind, Kind::Settler(s) if s.stype == wusel_game::ids::settler::CARRIER)).count();
        eprintln!("level {level}, classic {classic}: {carriers} carriers, {} buildings", finished(&g, 1));
        assert!(classic || carriers >= finished(&g, 1).clamp(20, 60) * 9 / 10, "level {level}: {carriers} carriers");
        Some([0, 1, 2].map(|l| now[l].saturating_sub(before[l])))
    };
    let Some(easy) = trains(1, false) else { return };
    let [normal, hard, original] = std::thread::scope(|s| {
        [(2, false), (3, false), (3, true)].map(|(level, classic)| s.spawn(move || trains(level, classic).unwrap())).map(|t| t.join().unwrap())
    });
    eprintln!("trained: easy {easy:?}, normal {normal:?}, hard {hard:?}, original {original:?}");
    assert!(easy[0] > 2 * (easy[1] + easy[2]) && easy[2] == 0, "easy: {easy:?}");
    assert!(normal[0] > 0, "normal: {normal:?}");
    assert!(hard[0] + hard[1] == 0 && hard[2] >= 3, "hard: {hard:?}");
    assert!(original[0] > 0, "the original's: {original:?}");
}

/// With a limit a hard one has no more soldiers until the peace is over, and no heap of weapons that makes an army of them in the next
/// minute; then it goes on. Without one it would stand there with all it could make in the meantime.
#[test]
fn a_hard_one_keeps_to_its_limit_while_there_is_peace() {
    use wusel_game::ai::mil::weight;
    use wusel_game::ids::{building::WEAPONSMITH, good};
    const PEACE: u16 = 15;
    let soldiers = |g: &Game| g.entities.iter().filter(|e| e.alive && e.owner == 1 && matches!(&e.kind, Kind::Settler(s) if weight(s.stype) > 0)).count();
    // above those it begins with: when the peace ends, and as long after it; and the weapons made in the peace
    let run = |more: Option<usize>| {
        let mut g = game(RUSH)?;
        (g.tweaks.make_way, g.tweaks.sturdy_computers, g.tweaks.agreed.peace) = (true, true, PEACE);
        let barracks = arm(&mut g, 1, 12);
        give(&mut g, WEAPONSMITH);
        // (the map's script gives everybody two in the first moment)
        g.step(&[]);
        g.set_ai(1, 3);
        let first = soldiers(&g);
        if let Some(more) = more {
            g.set_ai_soldier_limit(1, (first + more) as u16);
        }
        let smith = g.entities.iter().find(|e| e.alive && e.owner == 1 && matches!(&e.kind, Kind::Building(b) if b.btype == WEAPONSMITH)).unwrap().id;
        let all = [0; 2].map(|_| {
            for _ in 0..u32::from(PEACE) * 840 {
                for id in [barracks, smith] {
                    for pid in g.entities.building(id).map(|b| b.piles.clone()).unwrap_or_default() {
                        let pile = g.entities.pile_mut(pid).unwrap();
                        if [good::GOLDBAR, good::COAL, good::IRONBAR].contains(&pile.good) {
                            pile.amount = 8;
                        }
                    }
                }
                g.step(&[]);
            }
            soldiers(&g).saturating_sub(first)
        });
        let made = [good::SWORD, good::BOW].map(|k| g.players[0].produced[usize::from(k)]);
        Some((all, made))
    };
    let Some(([held, after], made)) = run(Some(1)) else { return };
    let ([free, later], made_free) = run(None).unwrap();
    eprintln!("more soldiers at the end of the peace and as long after it: with a limit {held}, {after}, weapons {made:?}; without {free}, {later}, weapons {made_free:?}");
    // (one more may come if all of them sit in towers)
    assert!(held <= 2 && free > 2, "in the peace: {held} with a limit, {free} without");
    assert!(after > 2, "afterwards: {after}");
}

/// Only the hard level has the limit, and savegames from before there was one get it without losing what their scripts have set.
#[test]
fn the_limit_of_soldiers_is_for_hard_ones() {
    use wusel_game::ai::{VARS, var};
    let Some(mut g) = game(RUSH) else { return };
    g.set_ai(1, 2);
    g.ai_set_var(1, "AttackDelay", [7, 8, 9]);
    g.ai.players[0].vars.truncate(var::SOLDIER_LIMIT_IN_PEACE);
    assert_eq!(g.ai.players[0].var(var::SOLDIER_LIMIT_IN_PEACE), 0);
    g.set_ai_soldier_limit(1, 50);
    assert_eq!((g.ai.players[0].vars.len(), g.ai.players[0].var(var::SOLDIER_LIMIT_IN_PEACE), g.ai.players[0].var(var::ATTACK_DELAY)), (VARS.len(), 0, 8));
    g.set_ai(1, 3);
    assert_eq!((g.ai.players[0].var(var::SOLDIER_LIMIT_IN_PEACE), g.ai.players[0].var(var::ATTACK_DELAY)), (50, 9));
}

/// Computer players of a savegame from before they had soldiers of their own level and patience
/// (format 14) go on with that: an hour later both have more of everything.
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

/// Two hard ones against each other on a small map, with a peace of so many minutes; `chance` is
/// other luck.
fn rivals(peace: u16, chance: u32) -> Option<Game> {
    let map = install::find().and_then(|d| MapFile::open(&d.join(RUSH)).ok())?;
    // (with many goods at the beginning, as most matches are played)
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = 3;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < 2 { Slot { team: n as u8 + 1, kind: 3 } } else { Slot { team: 0, kind: 0 } };
    }
    let mut g = Game::from_map_with(&map, rules(), setup).unwrap();
    g.rng = Rand16::new(Rand16::GAME_SEED + chance);
    (g.tweaks.make_way, g.tweaks.sturdy_computers, g.tweaks.agreed.peace) = (true, true, peace);
    g.set_ai(1, 3);
    g.set_ai(2, 3);
    Some(g)
}

/// Easy and normal begin their wars as early as the original's do, but not in an agreed peace: nobody sets out before its last
/// minute, whatever their own time says.
#[test]
fn the_original_ones_keep_the_peace() {
    const PEACE: u16 = 60;
    for level in [1, 2] {
        let Some(mut g) = rivals(PEACE, 0) else { return };
        g.set_ai(1, level);
        g.set_ai(2, level);
        let attacks = |g: &Game| g.ai.players.iter().take(2).filter_map(|p| p.mil.as_ref()).map(|m| m.attacks).sum::<u32>();
        for minute in 1..PEACE {
            (0..60 * 14).for_each(|_| g.step(&[]));
            assert_eq!(attacks(&g), 0, "level {level}, minute {minute}");
        }
    }
}

/// Where the first two players have a building of a type, sites as well.
fn places(g: &Game, btype: u16) -> [Vec<Pos>; 2] {
    let is = |k: &Kind| matches!(k, Kind::Building(b) if b.btype == btype);
    [1, 2].map(|p| g.entities.iter().filter(|e| e.alive && e.owner == p && is(&e.kind)).map(|e| e.pos).collect())
}

/// Nobody attacks in an agreed peace, but soon after it they do: how well everybody fights counts
/// before an attack, and abroad they fight badly at first. By then they have a castle, too, if there is
/// room for one, which is so for one in two on this small map: when neither has one here, one of three
/// more matches has to show it.
#[test]
fn they_set_out_after_the_peace() {
    const PEACE: u16 = 40;
    let Some(mut g) = rivals(PEACE, 0) else { return };
    let attacks = |g: &Game| g.ai.players.iter().take(2).filter_map(|p| p.mil.as_ref()).map(|m| m.attacks).sum::<u32>();
    let mut first = None;
    for minute in 1..=PEACE + 20 {
        (0..60 * 14).for_each(|_| g.step(&[]));
        if attacks(&g) > 0 {
            first = Some(minute);
            break;
        }
    }
    let army = |p: u8| (g.ai.eval[usize::from(p) - 1].fighters, g.offence(p), g.defence(p));
    eprintln!("the first attack in minute {first:?}, their armies {:?} and {:?}", army(1), army(2));
    assert!(first.is_some_and(|m| m + 5 >= PEACE), "{first:?}");
    let (castles, barracks) = (places(&g, 48), places(&g, 24));
    let from_barracks = [0, 1].map(|p| castles[p].iter().filter_map(|c| barracks[p].iter().map(|b| b.dist(*c)).min()).max());
    eprintln!("castles {castles:?}, so far from the next barracks: {from_barracks:?}");
    assert!(castles.iter().all(|c| c.len() <= 2));
    let has_castle = |g: &Game| places(g, 48).iter().any(|c| !c.is_empty());
    let builds_one = |chance: u32| {
        let mut g = rivals(PEACE, chance).unwrap();
        let minute = (1..=PEACE).find(|_| {
            (0..60 * 14).for_each(|_| g.step(&[]));
            has_castle(&g)
        });
        eprintln!("with other luck ({chance}) a castle is begun in minute {minute:?}");
        minute.is_some()
    };
    assert!(has_castle(&g) || (1..=3).any(builds_one), "nobody ever begins a castle");
    let large = places(&g, 47);
    eprintln!("large towers {large:?}");
    // (three beside the barracks, and the one it began with)
    assert!(large.iter().all(|t| t.len() <= 4));
}

/// A castle that is ready is manned at once, and those who wait at home go into it one after the other, half of
/// them at most: with the hard one it is not one man alone who stands in it, as with the original's.
#[test]
fn those_at_home_go_into_the_castle() {
    let plays = |level: u8, classic: bool| -> Option<Vec<usize>> {
        let mut g = game(RUSH)?;
        (g.tweaks.make_way, g.tweaks.sturdy_computers) = (true, true);
        g.set_ai_classic(1, classic);
        // (there is no room for a castle in its first land)
        let start = g.players[0].start;
        let around = |at: Pos, reach: usize| Spiral::get().up_to(reach).iter().map(|e| at.offset(e.dx.into(), e.dy.into())).collect::<Vec<Pos>>();
        for c in around(start, 70) {
            if g.world.inside(c) && g.world.owner_at(c) == 0 {
                g.pioneer_claim(1, c);
            }
        }
        let at = around(start, 60).into_iter().find(|&c| g.check_build(1, 48, c).is_some()).expect("a place for a castle");
        let castle = g.place_finished_building(1, 48, at).unwrap();
        // (before there is a barracks every man is needed for the next towers)
        arm(&mut g, 1, 0);
        let room: Vec<Pos> = around(at, 18).into_iter().filter(|c| c.dist(at) > 8 && g.world.free(*c)).collect();
        for (n, c) in room.into_iter().step_by(7).take(30).enumerate() {
            let soldier = g.spawn_settler(1, if n % 3 == 2 { 32 } else { 29 }, c).unwrap();
            g.make_unit(soldier);
        }
        let soldiers = |g: &Game| g.entities.iter().filter(|e| e.alive && e.owner == 1 && matches!(&e.kind, Kind::Settler(s) if matches!(s.stype, 29..=34))).count();
        assert!(soldiers(&g) >= 24, "{} soldiers", soldiers(&g));
        g.step(&[]);
        g.set_ai(1, level);
        let inside = |g: &Game| g.mil.towers.get(&castle).filter(|t| t.occupied).map_or(0, |t| t.slots.iter().filter(|s| **s != 0).count());
        let half_minute = |_| {
            (0..30 * 14).for_each(|_| g.step(&[]));
            inside(&g)
        };
        Some((0..12).map(half_minute).collect())
    };
    let Some(easy) = plays(1, false) else { return };
    let [hard, original] = std::thread::scope(|s| [(3, false), (3, true)].map(|(level, classic)| s.spawn(move || plays(level, classic).unwrap())).map(|t| t.join().unwrap()));
    eprintln!("in the castle every half minute: easy {easy:?}, hard {hard:?}, the original's {original:?}");
    assert!([&easy, &hard].iter().all(|ours| ours.iter().skip(2).all(|n| *n > 0)), "{easy:?} and {hard:?} are in it");
    assert!(hard.last() > Some(&3) && hard.last() > original.last(), "{hard:?} are in it, {original:?} with the original's");
    assert_eq!(easy.last(), original.last(), "the easy one does as the original's");
}

/// The first half hour of two computer players: what they begin with, their levels, the most people
/// of each who were on strike at the same time in the first twenty minutes, at the end the two
/// towers of each, also those being built, that stand nearest to each other, the houses that had
/// nothing to do in their working area for the longest time (half minutes), those that waited for a
/// tool for the longest time, how many stone mines, and for how many half minutes a weaponsmith stood
/// before a barracks was begun.
struct Opening {
    goods: u8,
    levels: [u8; 2],
    on_strike: [usize; 2],
    nearest: [i32; 2],
    in_vain: [(usize, u16); 2],
    no_tool: [(usize, u16); 2],
    stone_mines: [usize; 2],
    no_barracks: [(usize, usize); 2],
    /// Toolsmiths that stand or are being built.
    smiths: [usize; 2],
}

fn openings() -> &'static [Opening] {
    static ALL: OnceLock<Vec<Opening>> = OnceLock::new();
    let play = |goods: u8, levels: [u8; 2]| {
        let map = MapFile::open(&install::find()?.join(RUSH)).ok()?;
        let mut setup = GameSetup::from_map(&map);
        setup.start_resources = goods;
        for (n, s) in setup.slots.iter_mut().enumerate() {
            *s = if n < 2 { Slot { team: n as u8 + 1, kind: 3 } } else { Slot { team: 0, kind: 0 } };
        }
        let mut g = Game::from_map_with(&map, rules(), setup).unwrap();
        (g.tweaks.make_way, g.tweaks.sturdy_computers) = (true, true);
        (1..).zip(levels).for_each(|(p, level)| g.set_ai(p, level));
        let (mut on_strike, mut in_vain, mut no_tool) = ([0; 2], [(0, 0); 2], [(0, 0); 2]);
        let (mut without_work, mut without_tool) = (BTreeMap::new(), BTreeMap::new());
        // (and at the end those in which one stood)
        let mut no_barracks = [(0, 0); 2];
        // (whose each tower was at first: conquered ones stand where the enemy wanted them)
        let is_tower = |k: &Kind| matches!(k, Kind::Building(b) if matches!(b.btype, 46 | 47));
        let mut built_by = BTreeMap::new();
        for half_minute in 1..=60 {
            for e in g.entities.iter().filter(|e| e.alive && is_tower(&e.kind)) {
                built_by.entry(e.uid).or_insert(e.owner);
            }
            (0..30 * 14).for_each(|_| g.step(&[]));
            for (p, most) in (1u8..).zip(&mut on_strike).filter(|_| half_minute <= 40) {
                let now = g.entities.iter().filter(|e| e.alive && e.owner == p && matches!(&e.kind, Kind::Settler(s) if s.strike)).count();
                *most = now.max(*most);
            }
            for (p, n) in (1u8..).zip(&mut no_barracks) {
                let barracks = || g.entities.iter().filter(|e| e.alive && e.owner == p).filter_map(|e| if let Kind::Building(b) = &e.kind { Some(b) } else { None }).filter(|b| b.btype == 24);
                n.0 += usize::from(running(&g, p, 22) > 0 && barracks().next().is_none());
                n.1 += usize::from(barracks().any(|b| b.site.is_none()));
            }
            let houses = g.entities.iter().filter(|e| e.alive && (1..=2).contains(&e.owner));
            for (e, btype) in houses.filter_map(|e| if let Kind::Building(b) = &e.kind { Some((e, b.btype)) } else { None }) {
                // (stonecutters, waterworks, fishers, hunters)
                let idle = (4..=7).contains(&btype) && g.why_idle(e.id) == Some(Idle::NothingFound);
                let since = without_work.entry(e.uid).or_insert(0);
                *since = if idle { *since + 1 } else { 0 };
                let most = &mut in_vain[usize::from(e.owner) - 1];
                *most = (*since, btype).max(*most);
                let since = without_tool.entry(e.uid).or_insert(0);
                *since = if matches!(g.why_idle(e.id), Some(Idle::NoTool(_))) { *since + 1 } else { 0 };
                let most = &mut no_tool[usize::from(e.owner) - 1];
                *most = (*since, btype).max(*most);
            }
        }
        let nearest = [1, 2].map(|p| {
            let all = || g.entities.iter().filter(|e| e.alive && e.owner == p && is_tower(&e.kind));
            let conquered = all().filter(|e| built_by.get(&e.uid).is_some_and(|o| *o != p)).map(|e| e.pos).collect::<Vec<_>>();
            let towers: Vec<Pos> = all().map(|e| e.pos).filter(|at| !conquered.contains(at)).collect();
            eprintln!("goods {goods}, levels {levels:?}, player {p}: towers of its own {towers:?}, conquered {conquered:?}");
            let pairs = towers.iter().enumerate().flat_map(|(n, a)| towers[..n].iter().map(|b| a.dist(*b)));
            pairs.min().unwrap_or(i32::MAX)
        });
        let count = |btype: u16| [1, 2].map(|p| g.entities.iter().filter(|e| e.alive && e.owner == p && matches!(&e.kind, Kind::Building(b) if b.btype == btype)).count());
        let (stone_mines, smiths) = (count(14), count(21));
        Some(Opening { goods, levels, on_strike, nearest, in_vain, no_tool, stone_mines, no_barracks, smiths })
    };
    ALL.get_or_init(|| {
        std::thread::scope(|s| {
            let matches = [(1, [3, 1]), (1, [2, 3]), (2, [3, 1]), (2, [2, 3]), (3, [3, 1]), (3, [2, 3])];
            let all: Vec<_> = matches.into_iter().map(|(goods, levels)| s.spawn(move || play(goods, levels))).collect();
            all.into_iter().filter_map(|t| t.join().unwrap()).collect()
        })
    })
}

/// With few goods there is neither a rod nor a scythe: only a toolsmith makes one, and without him nothing
/// goes on. (Easy ones may take longer.)
#[test]
fn with_few_goods_they_have_a_toolsmith() {
    for o in openings() {
        eprintln!("goods {}, levels {:?}: toolsmiths {:?}", o.goods, o.levels, o.smiths);
        for (level, smiths) in o.levels.into_iter().zip(o.smiths) {
            assert!(level == 1 || o.goods != 1 || smiths > 0, "goods {}, levels {:?}: {:?}", o.goods, o.levels, o.smiths);
        }
    }
}

/// Whoever is strong enough sets out with nearly everybody at once, and whoever is not stays at home.
#[test]
fn one_army_goes_or_none() {
    let Some(mut g) = game(RUSH) else { return };
    (g.tweaks.make_way, g.tweaks.sturdy_computers) = (true, true);
    for (p, soldiers) in [(1, 60), (2, 15)] {
        arm(&mut g, p, soldiers);
        g.set_ai(p, 3);
        // (abroad as well as at home: only how many there are counts)
        g.mil.players[usize::from(p) - 1].strength_override = 100;
        g.ai_set_var(p, "AttackDelay", [1, 1, 1]);
    }
    let attacks = |g: &Game| [0, 1].map(|p: usize| g.ai.players[p].mil.as_ref().map_or(0, |m| m.attacks));
    let gone = |g: &Game| {
        let squads = &g.ai.players[0].mil.as_ref().unwrap().squads;
        // (2: on their way to an enemy)
        let men = |out: bool| squads.iter().filter(|s| !out || s.target != 0).map(|s| s.members.len()).sum::<usize>();
        (men(true), men(false))
    };
    for half_minute in 1..=60 {
        for _ in 0..30 * 14 {
            g.step(&[]);
            if attacks(&g) != [0, 0] {
                break;
            }
        }
        let now = attacks(&g);
        if now != [0, 0] {
            let (out, all) = gone(&g);
            eprintln!("after {half_minute} half minutes: attacks {now:?}, {out} of {all} are on their way");
            assert_eq!(now[1], 0, "the weaker one attacks");
            assert!(out * 10 >= all * 6, "only {out} of {all} go");
            return;
        }
    }
    panic!("nobody attacks: {}", summary(&g, 1));
}

/// Whoever has no bed goes on strike. That does not happen to a computer player in the first twenty
/// minutes, whatever its level is and however much it begins with.
#[test]
fn nobody_is_on_strike_at_the_start() {
    for o in openings() {
        eprintln!("goods {}, levels {:?}: at most {:?} on strike", o.goods, o.levels, o.on_strike);
    }
    assert!(openings().iter().all(|o| o.on_strike == [0; 2]));
}

/// A tower brings land, and two at the same place bring no more of it than one.
#[test]
fn no_two_towers_beside_each_other() {
    for o in openings() {
        eprintln!("goods {}, levels {:?}: towers at least {:?} apart", o.goods, o.levels, o.nearest);
    }
    assert!(openings().iter().all(|o| o.nearest.iter().all(|d| *d >= 20)));
}

/// No waterworks stands where there is no water, and whoever has cut the last rocks or caught the
/// last fish around him goes elsewhere or is given up soon.
#[test]
fn no_house_works_in_vain() {
    for o in openings() {
        eprintln!("goods {}, levels {:?}: nothing to do for (half minutes, house) {:?}; {:?} stone mines", o.goods, o.levels, o.in_vain, o.stone_mines);
    }
    assert!(openings().iter().all(|o| o.in_vain.iter().all(|h| h.0 < 6) && o.stone_mines.iter().all(|n| *n <= 5)));
}

/// What needs a tool is begun when there is one for it, also when several are begun at once: a mine
/// that never gets its miner may be the only one with iron, and then there is no other tool either.
#[test]
fn no_house_waits_for_its_tool() {
    for o in openings() {
        eprintln!("goods {}, levels {:?}: without a tool for (half minutes, house) {:?}", o.goods, o.levels, o.no_tool);
    }
    // (one house in a dozen towns may wait a little longer)
    let waited: Vec<usize> = openings().iter().flat_map(|o| o.no_tool).map(|h| h.0).collect();
    assert!(waited.iter().filter(|n| **n >= 6).count() <= 1 && waited.iter().all(|n| *n <= 14), "{waited:?}");
}

/// The first weapons of a hard one do not lie about until somebody looks for a place for a barracks. (The others take their
/// time, as the original's do.)
#[test]
fn a_barracks_is_begun_with_the_first_weaponsmith() {
    if openings().is_empty() {
        return;
    }
    for o in openings() {
        eprintln!("goods {}, levels {:?}: (half minutes a weaponsmith was there and no barracks begun, a barracks stood) {:?}", o.goods, o.levels, o.no_barracks);
    }
    // (it needs much room, and five minutes may go by until there is some; one town in thirty waits
    // for a new tower's land)
    let hard = |o: &Opening| o.levels.into_iter().zip(o.no_barracks).filter(|x| x.0 == 3).map(|x| x.1.0).collect::<Vec<usize>>();
    let waited: Vec<usize> = openings().iter().flat_map(hard).collect();
    assert!(waited.iter().filter(|n| **n > 10).count() <= 1 && waited.iter().all(|n| *n <= 28), "{waited:?}");
    let stands = openings().iter().flat_map(|o| o.no_barracks).filter(|n| n.1 > 0).count();
    assert!(stands >= 6, "{stands} have a barracks after half an hour");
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
        (0..10 * 14).for_each(|_| g.step(&[]));
        let at: Vec<Pos> = g.entities.iter().filter(|e| e.alive && e.owner == 1 && matches!(&e.kind, Kind::Settler(s) if s.stype == PIONEER)).map(|e| e.pos).collect();
        assert!(g.leads_pioneers(1) && !g.leads_pioneers(0), "only a computer player's are led");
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

/// What a hard computer player's pioneers close in is its land, too, so that no holes with borders
/// around them are left. People's pioneers, and those of the computer players as they were, take
/// one field at a time. (What lies below trees and stones goes over for everybody.)
#[test]
fn pioneers_leave_no_holes() {
    use wusel_game::grid::DIRS;
    let taken = |level: u8, sturdy: bool, tree: bool| {
        let mut g = game(RUSH)?;
        g.tweaks.sturdy_computers = sturdy;
        g.step(&[(0, Command::SetAi { player: 1, level })]);
        let around = |c: Pos| DIRS.map(|d| c.offset(d.0, d.1));
        let bare = |c: Pos| g.world.inside(c) && g.world.owner_at(c) == 0;
        let middle = (0..g.world.cells()).map(|i| g.world.pos(i)).find(|&c| bare(c) && g.world.blocked(c) == tree && around(c).iter().all(|&n| bare(n) && !g.world.blocked(n))).expect("nobody's land");
        around(middle).iter().for_each(|&c| g.pioneer_claim(1, c));
        assert!(around(middle).iter().all(|&c| g.world.owner_at(c) == 1));
        Some(g.world.owner_at(middle))
    };
    let Some(hard) = taken(3, true, false) else { return };
    assert_eq!((hard, taken(3, false, false), taken(2, false, false), taken(0, true, false)), (1, Some(1), Some(0), Some(0)));
    assert_eq!([(3, true), (3, false), (0, true)].map(|(level, sturdy)| taken(level, sturdy, true)), [Some(1); 3]);
}

/// Houses bring their people once. A sturdy computer player that is short of people pulls an empty
/// one down and builds the next one on the same ground; the original's lets them stand.
#[test]
fn empty_houses_are_renewed() {
    const HOUSE: u16 = 41;
    let renewed = |sturdy: bool| {
        let mut g = game(RUSH)?;
        (g.tweaks.make_way, g.tweaks.sturdy_computers) = (sturdy, sturdy);
        g.set_ai_classic(1, !sturdy);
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
        Some((0..20 * 840).any(|_| {
            g.step(&[]);
            is_new(&g)
        }))
    };
    let Some(sturdy) = renewed(true) else { return };
    assert_eq!((sturdy, renewed(false)), (true, Some(false)));
}

/// A computer player tears down its small towers away from everybody else, those whose land others hold as
/// well and those at the border, too: it loses no land by it, and never the last one with a soldier in it.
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
        (0..840).for_each(|_| g.step(&[]));
        let (now, has) = (towers(&g), land(&g, 1));
        let lost: Vec<Pos> = before.iter().filter(|t| !now.contains(t)).map(|t| t.1).collect();
        assert!(lost.is_empty() || has >= had, "minute {minute}: {had} fields before, {has} without the towers at {lost:?}");
        for at in lost {
            let foreign = |c: Pos| g.world.inside(c) && !matches!(g.world.owner_at(c), 0 | 1);
            assert!(!Spiral::get().up_to(37).iter().any(|e| foreign(at.offset(e.dx.into(), e.dy.into()))), "minute {minute}: a tower at the border, {at:?}");
            gone += 1;
        }
        (before, had) = (now, has);
    }
    // (how far it is from each to the next one and to the border)
    let border = |at: Pos| Spiral::get().entries.iter().map(|e| at.offset(e.dx.into(), e.dy.into())).find(|c| g.world.inside(*c) && !g.world.blocked(*c) && g.world.owner_at(*c) != 1).map_or(0, |c| c.dist(at));
    let next = |t: &(Id, Pos)| before.iter().filter(|o| o.0 != t.0).map(|o| o.1.dist(t.1)).min().unwrap_or(0);
    let left: Vec<(i32, i32)> = before.iter().map(|t| (next(t), border(t.1))).collect();
    let manned = g.mil.towers.iter().filter(|(id, t)| t.occupied && g.entities.get(**id).is_some_and(|e| e.alive && e.owner == 1)).count();
    // (whoever is told to tear everything down that is not near the enemy has only new ones left there)
    let enemy: Vec<Pos> = g.mil.towers.keys().filter_map(|&id| g.entities.get(id)).filter(|e| e.alive && e.owner == 2).map(|e| e.pos).collect();
    // (nor do those go that hold the land against somebody else's)
    let foreign = |c: Pos| g.world.inside(c) && !matches!(g.world.owner_at(c), 0 | 1);
    let at_border = |at: Pos| Spiral::get().up_to(74).iter().any(|e| foreign(at.offset(e.dx.into(), e.dy.into())));
    // (nor with the other's soldiers near)
    let people: Vec<Pos> = g.entities.iter().filter(|e| e.alive && e.owner == 2 && matches!(e.kind, Kind::Settler(_))).map(|e| e.pos).collect();
    let alone = |at: Pos| enemy.iter().all(|e| e.dist(at) > 150) && people.iter().all(|e| e.dist(at) > 74);
    let quiet = before.iter().filter(|t| t.1.dist(g.players[0].start) > 20 && alone(t.1) && !at_border(t.1)).count();
    eprintln!("{gone} torn down, {} left, {quiet} of them far from the enemy, {manned} manned: {left:?}", before.len());
    assert!(gone > 0 && manned > 0 && quiet <= 3);
}

fn off_is_empty(g: &Game) -> bool {
    g.ai.players[0].mil.as_ref().is_none_or(|m| m.off.is_empty())
}

/// Where the towers of several players overlap, whoever had the land first keeps it: no field
/// changes hands but by a tower that is manned, taken or gone, or by a pioneer.
#[test]
fn nothing_changes_at_a_border_while_no_tower_changes() {
    let Some(mut g) = game("Map/Multiplayer/Issos Brawl.map") else { return };
    for (p, player) in (1..).zip(g.mil.players.iter_mut()) {
        player.alliance = p;
    }
    let orders: Vec<_> = (1..=4).map(|player| (0, Command::SetAi { player, level: 2 })).collect();
    g.step(&orders);
    let towers = |g: &Game| -> Vec<_> { g.mil.towers.iter().map(|(&id, t)| (id, t.uid, t.occupied, g.entities.get(id).map(|e| e.owner))).collect() };
    let pioneer = |g: &Game, c: Pos| {
        let is = |k: &Kind| matches!(k, Kind::Settler(s) if s.stype == wusel_game::specialists::PIONEER);
        g.entities.iter().any(|e| e.alive && is(&e.kind) && e.pos.dist(c) <= 3)
    };
    let (mut land, mut stand) = (g.world.owner.to_vec(), towers(&g));
    let (mut events, mut quiet, mut dug) = (0, 0, 0);
    for _ in 0..12 * 60 {
        let mut same = true;
        for _ in 0..14 {
            g.step(&[]);
            let now = towers(&g);
            same &= now == stand;
            stand = now;
        }
        let now = g.world.owner.to_vec();
        if same {
            quiet += 1;
            for i in (0..now.len()).filter(|&i| now[i] != land[i]) {
                let c = g.world.pos(i);
                assert!(pioneer(&g, c), "{c:?} went from {} to {} at tick {}", land[i], now[i], g.tick);
                dug += 1;
            }
        } else {
            events += 1;
        }
        land = now;
    }
    // (there are such borders, and the stones on them are where they belong)
    let foreign = |i: usize| {
        let c = g.world.pos(i);
        land[i] != 0 && wusel_game::grid::DIRS.iter().any(|d| !matches!(g.world.owner_at(c.offset(d.0, d.1)), 0) && g.world.owner_at(c.offset(d.0, d.1)) != land[i])
    };
    let meet = (0..land.len()).filter(|&i| foreign(i)).count();
    eprintln!("{quiet} quiet seconds, {events} with a tower that changed, {dug} fields of pioneers, {meet} fields where two players meet");
    assert!(meet > 100 && quiet > 300);
    let stones = g.mil.border.to_vec();
    g.rebuild_border();
    assert!(stones == g.mil.border.to_vec(), "border stones out of place");
}

/// What the computer players ask for instead of going through the whole map themselves is what they would find there.
#[test]
fn the_list_of_everybodys_squares_is_right() {
    let Some(mut g) = game("Map/Multiplayer/Issos Brawl.map") else { return };
    let orders: Vec<_> = (1..=4).map(|player| (0, Command::SetAi { player, level: 2 })).collect();
    g.step(&orders);
    let mut most = 0;
    for _ in 0..5 * 60 {
        (0..14).for_each(|_| g.step(&[]));
        let res = &g.ai.res;
        for p in 0..=5u8 {
            let all = (0..res.h).flat_map(|y| (0..res.w).map(move |x| (x, y)));
            let found: Vec<_> = all.filter(|q| res.get(q.0, q.1).is_some_and(|s| s.owned_by(p) > 0)).collect();
            assert_eq!(res.owned(p), found, "player {p} at tick {}", g.tick);
            most = if p > 0 { found.len().max(most) } else { most };
        }
    }
    assert!(most > 9, "nobody has won any land");
}
