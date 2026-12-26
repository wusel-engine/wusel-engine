use wusel_formats::{install, map::MapFile};
use wusel_game::entity::Kind;
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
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

fn run(g: &mut Game, from: u32, to: u32, cmds_at: &[(u32, u8, Command)]) {
    for t in from..to {
        let cmds: Vec<(u8, Command)> = cmds_at
            .iter()
            .filter(|c| c.0 == t)
            .map(|c| (c.1, c.2.clone()))
            .collect();
        g.step(&cmds);
    }
}

#[test]
fn deterministic_and_resumable() {
    let Some(mut a) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let cmds = [(
        0,
        1,
        Command::Wander {
            player: 1,
            on: true,
        },
    )];
    let mut b = a.clone();
    let t0 = std::time::Instant::now();
    run(&mut a, 0, 1500, &cmds);
    eprintln!(
        "1500 ticks: {:?}, {} entities",
        t0.elapsed(),
        a.entities.iter().count()
    );
    run(&mut b, 0, 700, &cmds);
    let bytes = bincode::serialize(&b).unwrap();
    eprintln!("snapshot {} bytes", bytes.len());
    let mut c: Game = bincode::deserialize(&bytes).unwrap();
    c.rebuild_derived(rules());
    run(&mut c, 700, 1500, &cmds);
    assert_eq!(a.state_hash(), c.state_hash());
}

/// First position near the player's start where `btype` can be placed.
pub fn find_site(g: &Game, player: u8, btype: u16) -> Option<Pos> {
    let start = g.players[player as usize - 1].start;
    Spiral::get()
        .up_to(30)
        .iter()
        .map(|e| start.offset(e.dx as i32, e.dy as i32))
        .find(|&p| g.check_build(player, btype, p).is_some())
}

#[test]
fn construction_completes() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let names = rules();
    let wood = names.names().g("BUILDING_WOODCUTTERHUT") as u16;
    let at = find_site(&g, 1, wood).expect("a woodcutter site");
    let check = g.check_build(1, wood, at).unwrap();
    eprintln!(
        "woodcutter at {at:?}: level {} cost {}",
        check.level, check.cost
    );
    run(
        &mut g,
        0,
        1,
        &[(
            0,
            1,
            Command::Build {
                player: 1,
                btype: wood,
                at,
            },
        )],
    );
    let site = g.world.map_obj[g.world.idx(at)];
    assert!(
        g.entities.building(site).is_some_and(|b| b.site.is_some()),
        "site placed"
    );
    let mut done_at = None;
    for t in 1..6000 {
        g.step(&[]);
        let b = g.entities.building(site).unwrap();
        if t % 500 == 0 {
            if let Some(s) = &b.site {
                for &p in &s.piles {
                    if let Some(pl) = g.entities.pile(p) {
                        eprintln!(
                            "   pile good {} amount {} coming {}",
                            pl.good, pl.amount, pl.coming
                        );
                    }
                }
                for &d in &s.diggers {
                    let e = g.entities.get(d).unwrap();
                    eprintln!(
                        "   digger {d} at {:?}: {:?}",
                        e.pos,
                        g.entities.settler(d).map(|s| (&s.activity, s.walker.state))
                    );
                }
                let left: Vec<_> = s
                    .dig
                    .iter()
                    .filter(|(c, t)| g.world.height[g.world.idx(*c)] != *t)
                    .collect();
                eprintln!("   undone cells {:?}", left);
                let stock: Vec<(u8, u8, bool)> = g
                    .entities
                    .iter()
                    .filter_map(|e| match &e.kind {
                        Kind::Pile(p) if p.good == 7 || p.good == 32 => {
                            Some((p.good, p.amount, g.eco_of(e.pos) == g.eco_of(at)))
                        }
                        _ => None,
                    })
                    .collect();
                eprintln!("   board/stone piles (good, amount, same eco): {:?}", stock);
                eprintln!(
                    "t{t}: stage {} level_left {} diggers {} builders {} work {}/{} consumed {:?}",
                    s.stage,
                    s.level_left,
                    s.diggers.len(),
                    s.builders.len(),
                    s.work_done,
                    s.work_total,
                    s.consumed
                );
            }
        }
        if b.site.is_none() {
            done_at = Some(t);
            break;
        }
    }
    for e in g.entities.iter() {
        if let Kind::Settler(s) = &e.kind {
            if !s.is_idle() {
                let nx = s.walker.next;
                let occ = nx.map(|n| g.world.map_obj[g.world.idx(n)]).unwrap_or(0);
                let occ_desc = g.entities.settler(occ).map(|o| {
                    format!(
                        "stype {} idle {} act {:?}",
                        o.stype,
                        o.is_idle(),
                        std::mem::discriminant(&o.activity)
                    )
                });
                eprintln!(
                    "busy {} stype {} at {:?} next {:?} blocked {} occ {} {:?} state {:?}",
                    e.id,
                    s.stype,
                    e.pos,
                    nx,
                    nx.map(|n| g.world.blocked(n)).unwrap_or(false),
                    occ,
                    occ_desc,
                    s.walker.state
                );
            }
        }
    }
    let count = |t: u16| {
        g.entities
            .iter()
            .filter(|e| e.owner == 1 && matches!(&e.kind, Kind::Settler(s) if s.stype == t))
            .count()
    };
    eprintln!(
        "player 1: carriers {} diggers {} builders {} want d/b {} {}",
        count(1),
        count(2),
        count(3),
        g.players[0].want_diggers,
        g.players[0].want_builders
    );
    let hammers: Vec<(u8, u8)> = g
        .entities
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Pile(p) if p.good == 18 || p.good == 31 => Some((p.good, p.amount)),
            _ => None,
        })
        .collect();
    eprintln!("hammer/shovel piles {hammers:?}");
    let carriers_busy = g
        .entities
        .iter()
        .filter(|e| matches!(&e.kind, Kind::Settler(s) if !s.is_idle()))
        .count();
    eprintln!("done at {done_at:?}, busy settlers {carriers_busy}");
    assert!(done_at.is_some(), "construction did not finish");
}

#[test]
fn production_chain() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let r = rules();
    let mut sites = Vec::new();
    for name in [
        "BUILDING_WOODCUTTERHUT",
        "BUILDING_STONECUTTERHUT",
        "BUILDING_FORESTERHUT",
        "BUILDING_SAWMILL",
    ] {
        let bt = r.names().g(name) as u16;
        let at = find_site(&g, 1, bt).expect(name);
        g.apply(
            1,
            &Command::Build {
                player: 1,
                btype: bt,
                at,
            },
        );
        sites.push((name, g.world.map_obj[g.world.idx(at)]));
    }
    let produced = |g: &Game, b: u32| -> u32 {
        g.entities.building(b).map_or(0, |bb| {
            bb.piles
                .iter()
                .filter_map(|&p| g.entities.pile(p))
                .filter(|p| p.role == wusel_game::entity::PileRole::Production)
                .map(|p| p.amount as u32 + p.leaving as u32)
                .sum()
        })
    };
    let mut t0 = None;
    for t in 0..14_000 {
        g.step(&[]);
        if t % 2000 == 1999 {
            let line: Vec<String> = sites
                .iter()
                .map(|(n, id)| {
                    let b = g.entities.building(*id).unwrap();
                    format!(
                        "{}: {} worker {} out {}",
                        &n[9..],
                        if b.site.is_some() { "site" } else { "ready" },
                        b.worker_inside,
                        produced(&g, *id)
                    )
                })
                .collect();
            eprintln!("t{t}: {}", line.join(" | "));
            for (n, id) in &sites {
                let b = g.entities.building(*id).unwrap();
                let w = g.entities.settler(b.worker);
                eprintln!(
                    "    {n}: role {:?} worker {} act {:?} search {:?}",
                    b.role,
                    b.worker,
                    w.map(|s| match &s.activity {
                        wusel_game::entity::Activity::Job(r) =>
                            format!("job {} node {} target {:?}", r.list, r.node, r.target),
                        a => format!("{a:?}"),
                    }),
                    b.search
                );
            }
        }
        if t0.is_none()
            && sites
                .iter()
                .all(|(_, id)| g.entities.building(*id).unwrap().site.is_none())
        {
            t0 = Some(t);
        }
    }
    eprintln!("all built at {t0:?}");
    let trees_planted = g
        .entities
        .iter()
        .filter(|e| matches!(e.kind, Kind::Deco(_)))
        .count();
    eprintln!("growing/felled trees: {trees_planted}");
    let boards_total: u32 = g
        .entities
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Pile(p) if p.good == 7 => Some(p.amount as u32),
            _ => None,
        })
        .sum();
    eprintln!("boards on the map: {boards_total}");
    assert!(t0.is_some());
}

/// Orders come from other machines: a place in one may be anywhere.
#[test]
fn places_far_outside_the_map() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let ids: Vec<_> = g.entities.iter().filter(|e| e.owner == 1).map(|e| e.id).collect();
    let far = [
        Pos { x: -601_292_963, y: 14 },
        Pos { x: 129, y: 7_929_983 },
        Pos { x: i32::MIN, y: i32::MAX },
        Pos { x: -1, y: -1 },
        Pos { x: g.world.w, y: g.world.h },
    ];
    for to in far {
        let mut cmds = vec![
            (1, Command::MoveUnits { player: 1, ids: ids.clone(), to, flags: 0 }),
            (1, Command::MoveSpecialists { player: 1, ids: ids.clone(), to }),
            (1, Command::MoveVehicles { player: 1, ids: ids.clone(), to }),
            (1, Command::VehicleAttack { player: 1, ids: ids.clone(), at: to }),
            (1, Command::DarkWork { player: 1, ids: ids.clone(), at: to }),
        ];
        cmds.extend((1..40).map(|btype| (1, Command::Build { player: 1, btype, at: to })));
        for &id in &ids {
            cmds.push((1, Command::Move { id, to }));
            cmds.push((1, Command::SetWorkArea { id, at: to }));
            cmds.push((1, Command::DarkFly { kopter: id, to }));
            cmds.extend((0..8).map(|spell| (1, Command::CastSpell { priest: id, spell, at: to })));
            cmds.extend((0..8).map(|spell| (1, Command::DarkShamanCast { shaman: id, spell, at: to })));
        }
        g.step(&cmds);
        run(&mut g, 0, 30, &[]);
    }
}

/// Up to 0.5.3458 a new match threw away the ore below trees and stones. A match saved then keeps its
/// land just as it was saved, one of today keeps the ore, and whoever loads goes on like whoever played on.
#[test]
fn a_saved_match_keeps_its_land() {
    use wusel_game::nature::{RES_WOOD, is_tree};
    for repairs in [false, true] {
        let Some(mut now) = game("Map/Campaign/XMD3_viking1.map") else { return };
        now.tweaks.small_repairs = repairs;
        let above: Vec<usize> = (0..now.world.cells())
            .filter(|&i| is_tree(now.world.deco[i]) && (1..=5).contains(&(now.world.resource[i] >> 4)))
            .collect();
        assert!(above.len() > 100, "{} trees above ore", above.len());
        let mut old = now.clone();
        for &i in &above {
            old.world.resource[i] = RES_WOOD | 1;
        }
        for (mut a, today) in [(old, false), (now, true)] {
            run(&mut a, 0, 300, &[]);
            let mut b: Game = bincode::deserialize(&bincode::serialize(&a).unwrap()).unwrap();
            b.rebuild_derived(rules());
            assert!(a.world.resource == b.world.resource && a.world.deco == b.world.deco, "the land as it was saved");
            let tree = *above.iter().find(|&&i| is_tree(a.world.deco[i]) && a.world.deco_stage[i] == 3).unwrap();
            let (ore, p) = (a.world.resource[tree], a.world.pos(tree));
            assert_eq!((1..=5).contains(&(ore >> 4)), today);
            assert_eq!(a.stands_at(tree) != 0, repairs || !today, "can be cut");
            for g in [&mut a, &mut b] {
                g.work_on_object(p);
                g.gather_from(p);
                run(g, 300, 900, &[]);
                assert_eq!(g.world.resource[tree], if today { ore } else { 0 });
            }
            assert!(a.world.resource == b.world.resource && a.world.deco == b.world.deco);
            assert_eq!(a.state_hash(), b.state_hash(), "repairs {repairs}, today {today}");
        }
    }
}
