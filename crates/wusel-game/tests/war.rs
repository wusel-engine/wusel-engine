//! How computer players wage war with `Tweaks::computer_tactics`: one army, the bowmen first, and home again when it is
//! losing. Skips silently when the game data is not installed.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use wusel_formats::{install, map::MapFile};
use wusel_game::ai::mil::{MilAi, sk, weight};
use wusel_game::entity::{Id, Kind};
use wusel_game::game::Game;
use wusel_game::grid::{Pos, Spiral};
use wusel_game::rng::Rand16;
use wusel_game::script::{GameSetup, Slot};

const SWORD: u16 = 29;
const BOW: u16 = 32;
/// Ticks of a minute.
const MINUTE: u32 = 840;
/// What its army is about: `War::step`.
const CLEARS: u8 = 3;
const STORMS: u8 = 4;

fn rules() -> Arc<wusel_game::rules::Rules> {
    static R: OnceLock<Arc<wusel_game::rules::Rules>> = OnceLock::new();
    R.get_or_init(|| Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), false).unwrap())).clone()
}

/// Two players on a map of the game, without anybody who thinks for them; `chance` is other luck.
fn two(map: &str, goods: u8, chance: u32) -> Option<Game> {
    let file = install::resolve(&install::find()?.join(format!("Map/Multiplayer/{map}.map")));
    let map = MapFile::open(&file).inspect_err(|e| eprintln!("skipped: {map}: {e}")).ok()?;
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = goods;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < 2 { Slot { team: n as u8 + 1, kind: 3 } } else { Slot { team: 0, kind: 0 } };
    }
    let mut g = Game::from_map_with(&map, rules(), setup).unwrap();
    g.rng = Rand16::new(Rand16::GAME_SEED + chance);
    (g.tweaks.make_way, g.tweaks.sturdy_computers, g.tweaks.computer_tactics) = (true, true, true);
    Some(g)
}

/// So many swordsmen and bowmen of a player come to stand around a place.
fn stand(g: &mut Game, p: u8, at: Pos, [swords, bows]: [usize; 2], far: std::ops::Range<usize>) {
    let free: Vec<Pos> = Spiral::get().entries[Spiral::get().first(far.start)..Spiral::get().first(far.end)]
        .iter()
        .map(|e| at.offset(e.dx.into(), e.dy.into()))
        .filter(|&c| g.world.inside(c) && g.world.free(c))
        .collect();
    let all = swords + bows;
    assert!(free.len() >= all, "no room for {all} soldiers");
    for k in 0..all {
        let stype = if k * bows / all.max(1) != (k + 1) * bows / all.max(1) { BOW } else { SWORD };
        let id = g.spawn_settler(p, stype, free[k * free.len() / all]).unwrap();
        g.make_unit(id);
    }
}

/// A computer player of this level with so many swordsmen and bowmen, who may set out at once, and a neighbour who only stands there.
fn field(level: u8, mine: [usize; 2], theirs: [usize; 2]) -> Option<Game> {
    let mut g = two("Rush Puppy", 2, 0)?;
    for (p, men) in [(1, mine), (2, theirs)] {
        let start = g.players[p as usize - 1].start;
        // (several towers make several groups)
        for r in [18, 24] {
            let ring = Spiral::get().first(r)..Spiral::get().last(r);
            let at = Spiral::get().entries[ring].iter().map(|e| start.offset(e.dx.into(), e.dy.into())).find(|&c| g.check_build(p, 46, c).is_some());
            if let Some(at) = at {
                g.place_finished_building(p, 46, at);
            }
        }
        stand(&mut g, p, start, men, 12..17);
        // (abroad as well as at home: only how many there are counts)
        g.mil.players[usize::from(p) - 1].strength_override = 100;
    }
    g.set_ai(1, level);
    g.set_ai(2, 0);
    g.ai_set_var(1, "AttackDelay", [1, 1, 1]);
    Some(g)
}

/// Two of the middle level that are equally strong leave each other alone for hours: this one is content with so many percent.
fn bold(g: &mut Game, p: u8, percent: i32) {
    for what in ["AttackThresholdPartial", "AttackThresholdTotal"] {
        g.ai_set_var(p, what, [percent; 3]);
    }
}

fn mind(g: &Game, p: u8) -> Option<&MilAi> {
    g.ai.players.get(usize::from(p) - 1)?.mil.as_ref()
}

/// What its army is about: the state of the attack and the step of the war.
fn now(g: &Game, p: u8) -> [u8; 2] {
    mind(g, p).map_or([0; 2], |m| [m.attack.state, m.war.step])
}

/// Goes on until it is so, at most so many minutes.
fn until(g: &mut Game, minutes: u32, so: impl Fn(&Game) -> bool) -> bool {
    (0..minutes * MINUTE).any(|_| {
        g.step(&[]);
        so(g)
    })
}

/// Who is with the army: where and what.
fn army(g: &Game) -> Vec<(Pos, u16)> {
    let out = mind(g, 1).into_iter().flat_map(|m| &m.squads).filter(|s| s.kind == sk::ATTACK && !s.sneaking);
    out.flat_map(|s| &s.members).filter_map(|m| Some((g.entities.get(m.0)?.pos, g.entities.settler(m.0)?.stype))).collect()
}

fn worth(men: &[(Pos, u16)]) -> i32 {
    men.iter().map(|m| weight(m.1)).sum()
}

/// The soldiers of the second player around a place.
fn foes(g: &Game, at: Pos, far: i32) -> Vec<(Pos, u16)> {
    let is = |e: &&wusel_game::entity::Entity| e.alive && e.owner == 2 && e.pos.dist(at) <= far;
    let all = g.entities.iter().filter(is).filter_map(|e| match &e.kind {
        Kind::Settler(s) if s.visible && weight(s.stype) > 0 => Some((e.pos, s.stype)),
        _ => None,
    });
    all.collect()
}

fn owner(g: &Game, id: Id) -> u8 {
    g.entities.get(id).map_or(0, |e| e.owner)
}

/// What is enough to go on is not enough to begin, or it would go to and fro: with four fifths of what stands against it an army goes
/// on, and nobody sets out. With far less it goes home, rests, and doesn't come back while the others are so many.
#[test]
fn an_army_that_is_losing_goes_home_and_rests() {
    for level in [2, 3] {
        let Some(mut g) = field(level, [50, 25], [4, 0]) else { return };
        assert!(until(&mut g, 30, |g| now(g, 1)[0] == 3), "level {level}: nobody sets out, {:?}", mind(&g, 1).map(|m| &m.attack));
        let goal = mind(&g, 1).unwrap().attack.target_pos;
        let there = worth(&foes(&g, goal, 32));
        let more = |g: &Game, percent: i32, there: i32| ((worth(&army(g)) * 100 / percent - there).max(0) / weight(SWORD)) as usize;
        let n = more(&g, 80, there);
        eprintln!("level {level}: {} set out against {there}, and {n} more come", army(&g).len());
        stand(&mut g, 2, goal, [n, 0], 8..24);
        for _ in 0..MINUTE / 6 {
            g.step(&[]);
            assert_eq!(now(&g, 1)[0], 3, "level {level}: it turns round at once");
        }
        let n = more(&g, 25, worth(&foes(&g, goal, 32)));
        stand(&mut g, 2, goal, [n, 0], 8..30);
        assert!(until(&mut g, 1, |g| now(g, 1)[0] == 0), "level {level}: it goes on against {n} more");
        let (rests, attacks, left) = (mind(&g, 1).unwrap().war.rests, mind(&g, 1).unwrap().attacks, army(&g).len());
        assert!(left == 0 && rests >= g.tick + 2 * MINUTE, "level {level}: {left} are still out, and it rests until {rests}");
        let turned = g.tick;
        assert!(!until(&mut g, 10, |g| now(g, 1)[0] != 0), "level {level}: {} ticks later it sets out again", g.tick - turned);
        assert_eq!(mind(&g, 1).unwrap().attacks, attacks);
    }
    for level in [2, 3] {
        let Some(mut g) = field(level, [50, 25], [110, 0]) else { return };
        assert!(!until(&mut g, 10, |g| now(g, 1)[0] != 0), "level {level}: it sets out with two thirds of what it needs");
    }
}

/// Swordsmen stay behind until the bowmen have cleared the place, and then they take the tower.
#[test]
fn swordsmen_wait_for_bowmen() {
    for level in [2, 3] {
        let Some(mut g) = field(level, [40, 50], [4, 0]) else { return };
        assert!(until(&mut g, 30, |g| now(g, 1)[0] == 3), "level {level}: nobody sets out");
        let (goal, target) = (mind(&g, 1).unwrap().attack.target_pos, mind(&g, 1).unwrap().attack.target);
        stand(&mut g, 2, goal, [20, 0], 5..12);
        let begins = g.tick;
        // (who fights runs after his enemy; nobody stands about there)
        let (mut there, mut all) = (0, 0);
        while now(&g, 1) == [3, CLEARS] && g.tick < begins + 5 * MINUTE {
            g.step(&[]);
            let swordsmen: Vec<i32> = army(&g).iter().filter(|m| m.1 < BOW).map(|m| m.0.dist(goal)).collect();
            (there, all) = (there + swordsmen.iter().filter(|d| **d < 12).count(), all + swordsmen.len());
        }
        let left = foes(&g, goal, 20).len();
        eprintln!("level {level}: cleared in {} ticks, {left} enemies are left, {there} of {all} looks at a swordsman found him at the tower", g.tick - begins);
        assert_eq!(now(&g, 1), [3, STORMS], "level {level}");
        assert!(left <= 8, "level {level}: {left} of 20 are still there");
        assert!(there * 10 <= all, "level {level}: {there} of {all}: the swordsmen are at the tower before it is cleared");
        assert!(until(&mut g, 10, |g| owner(g, target) != 2), "level {level}: nobody takes the tower");
    }
}

/// Without bowmen, or with too few, nobody waits for them.
#[test]
fn swordsmen_go_alone_without_bowmen() {
    for (level, bows) in [(2, 0), (3, 0), (2, 3), (3, 3)] {
        let Some(mut g) = field(level, [70, bows], [4, 0]) else { return };
        assert!(until(&mut g, 30, |g| now(g, 1)[0] == 3), "level {level}, {bows} bowmen: nobody sets out");
        let (goal, target) = (mind(&g, 1).unwrap().attack.target_pos, mind(&g, 1).unwrap().attack.target);
        stand(&mut g, 2, goal, [20, 0], 5..12);
        assert!(until(&mut g, 1, |g| now(g, 1)[1] == STORMS), "level {level}, {bows} bowmen: they wait, {:?}", now(&g, 1));
        assert!(until(&mut g, 10, |g| owner(g, target) != 2), "level {level}, {bows} bowmen: nobody takes the tower");
    }
}

/// In a whole match nobody sets out again before he has rested, and an army that has set out rarely turns round at once.
#[test]
fn nobody_goes_to_and_fro() {
    for level in [2, 3] {
        let Some(mut g) = two("Rush Puppy", 3, 5) else { return };
        for p in [1, 2] {
            g.set_ai(p, level);
            g.ai_set_var(p, "AttackDelay", [1, 1, 1]);
            bold(&mut g, p, 90);
        }
        let mut was = [[0u8; 2]; 2];
        // (when it set out, how often, how often it turned round, and how often within half a minute)
        let (mut began, mut out, mut home, mut soon) = ([0u32; 2], [0; 2], [0; 2], [0; 2]);
        let mut beaten = [0u32; 2];
        for _ in 0..90 * MINUTE {
            g.step(&[]);
            for (i, p) in [1u8, 2].into_iter().enumerate() {
                let (Some(m), is) = (mind(&g, p), now(&g, p)) else { continue };
                // (whoever takes a tower of his own back does not wait)
                if was[i][0] == 0 && is[0] != 0 && m.attack.against == 0 {
                    assert!(g.tick >= m.war.rests, "level {level}: {p} sets out at {} and wanted to rest until {}", g.tick, m.war.rests);
                }
                if was[i][0] == 1 && is[0] == 3 {
                    (began[i], out[i]) = (g.tick, out[i] + 1);
                }
                if m.war.beaten != beaten[i] {
                    beaten[i] = m.war.beaten;
                    home[i] += 1;
                    soon[i] += i32::from(was[i][0] == 3 && g.tick < began[i] + MINUTE / 2);
                }
                was[i] = is;
            }
            if g.winner().is_some() {
                break;
            }
        }
        eprintln!("level {level}: after {} minutes: set out {out:?}, turned round {home:?}, at once {soon:?}", g.tick / MINUTE);
        assert!(out.iter().sum::<i32>() > 0, "level {level}: no war");
        assert!(soon.iter().sum::<i32>() * 4 <= out.iter().sum::<i32>(), "level {level}: {soon:?} of {out:?} turn round at once");
    }
}

/// Without the rule all is as it was, and with it, too, for the easy one and for whoever the original made.
#[test]
fn others_wage_war_as_before() {
    let plays = |level: u8, rule: bool, old: bool| {
        let mut g = two("Rush Puppy", 3, 1)?;
        g.tweaks.computer_tactics = rule;
        for p in [1, 2] {
            g.set_ai(p, level);
            g.ai_set_var(p, "AttackDelay", [1, 1, 1]);
            if old {
                g.ai.players[usize::from(p) - 1].try_out("war=0-0-0").unwrap();
            }
        }
        let mut seen = Vec::new();
        for _ in 0..40 {
            (0..MINUTE).for_each(|_| g.step(&[]));
            g.tweaks.computer_tactics = false;
            seen.push(g.state_hash());
            g.tweaks.computer_tactics = rule;
        }
        let attacks: u32 = [1, 2].iter().filter_map(|p| mind(&g, *p)).map(|m| m.attacks).sum();
        assert!([1, 2].iter().filter_map(|p| mind(&g, *p)).all(|m| m.war.rests + m.war.beaten + m.war.since == 0), "level {level}");
        Some((seen, attacks))
    };
    for (level, old) in [(1, false), (2, true), (3, true)] {
        let (Some(with), Some(without)) = (plays(level, true, old), plays(level, false, false)) else { return };
        eprintln!("level {level}: {} attacks", without.1);
        assert!(with == without, "level {level}: {:?}", with.0.iter().zip(&without.0).position(|(a, b)| a != b));
    }
}

/// What the two have in the end: land and what their soldiers are worth.
fn has(g: &Game) -> [[i64; 2]; 2] {
    [1u8, 2].map(|p| {
        let soldiers = g.entities.iter().filter(|e| e.alive && e.owner == p).filter_map(|e| g.entities.settler(e.id)).map(|s| i64::from(weight(s.stype)));
        [g.world.owner.iter().filter(|o| **o == p).count() as i64, soldiers.sum()]
    })
}

/// What a player's army is about just now: how strong it is, and who stands around its goal.
fn told(g: &Game, p: u8, new: bool) -> String {
    let m = mind(g, p).unwrap();
    let of = |kind: u8| -> i32 { m.squads.iter().filter(|s| s.kind == kind).flat_map(|s| &s.members).filter_map(|m| g.entities.settler(m.0)).map(|s| weight(s.stype)).sum() };
    let goal = m.attack.target_pos;
    let around = g.entities.iter().filter(|e| e.alive && e.owner == 3 - p && e.pos.dist(goal) <= 32).filter_map(|e| g.entities.settler(e.id)).map(|s| weight(s.stype)).sum::<i32>();
    let all = has(g);
    format!(
        "{} min, {} ({p}) {:?}, army {} (at home {}) x{} against {around} x{}, goal is of {}, land {} : {}, soldiers {} : {}",
        g.tick / MINUTE,
        if new { "new" } else { "old" },
        now(g, p),
        of(sk::ATTACK),
        of(sk::DEFENCE),
        g.offence(p),
        g.defence(3 - p),
        owner(g, m.attack.target),
        all[usize::from(p) - 1][0],
        all[2 - usize::from(p)][0],
        all[usize::from(p) - 1][1],
        all[2 - usize::from(p)][1],
    )
}

/// Where a player's army is: each of its groups with the nearest enemy, the nearest tower of his, and how many of it fight.
fn around(g: &Game, p: u8) -> String {
    let m = mind(g, p).unwrap();
    let goal = m.attack.target_pos;
    let all = |one: fn(&Kind) -> bool| -> Vec<Pos> { g.entities.iter().filter(|e| e.alive && e.owner == 3 - p && one(&e.kind)).map(|e| e.pos).collect() };
    let men = all(|k| matches!(k, Kind::Settler(s) if s.visible && weight(s.stype) > 0));
    let towers: Vec<Pos> = g.mil.towers.keys().filter_map(|id| g.entities.get(*id)).filter(|e| e.alive && e.owner == 3 - p).map(|e| e.pos).collect();
    let groups = m.squads.iter().filter(|s| s.kind == sk::ATTACK).map(|s| {
        let at: Vec<Pos> = s.members.iter().filter_map(|m| g.entities.get(m.0)).map(|e| e.pos).collect();
        let n = at.len().max(1) as i32;
        let c = Pos::new(at.iter().map(|p| p.x).sum::<i32>() / n, at.iter().map(|p| p.y).sum::<i32>() / n);
        let [foe, tower] = [&men, &towers].map(|x| x.iter().map(|p| p.dist(c)).min().unwrap_or(-1));
        let fight = s.members.iter().filter(|m| g.unit(m.0).is_some_and(|u| u.target != 0)).count();
        let walk = s.members.iter().filter(|m| g.unit(m.0).is_some_and(|u| u.dest.is_some())).count();
        format!("{}@{},{} goal {} foe {foe} tower {tower} walk {walk} fight {fight}", at.len(), c.x, c.y, c.dist(goal))
    });
    format!("{:.2} min {:?} | {}", f64::from(g.tick) / f64::from(MINUTE), now(g, p), groups.collect::<Vec<_>>().join(" | "))
}

/// The new way against the old one, on several maps with several lucks, each twice with changed sides. Whoever is left, or has
/// more land and soldiers when the time is up, has won. It takes long and prints a table (`--ignored --nocapture`).
///
/// `WAR_LEVEL=2` only this level, `WAR_MINUTES=120`, `WAR_LUCKS=4` beginning with `WAR_FIRST=0`, `WAR_MAPS=Omega,Borderline`,
/// `WAR_THRESHOLD=100` lets both of the middle level set out with so many percent (or there is hardly a war between two of them),
/// `WAR_NEW=110-60-50` other numbers for the new one (`Skill::war`), `WAR_OLD` for the old one,
/// `WAR_TRACE=1` tells each step of every attack.
#[test]
#[ignore = "long: whole matches"]
fn new_against_old() {
    let text = |key: &str, usual: &str| std::env::var(key).unwrap_or_else(|_| usual.to_string());
    let number = |key: &str, usual: u32| text(key, &usual.to_string()).parse::<u32>().expect("a number");
    let (minutes, lucks, first) = (number("WAR_MINUTES", 120), number("WAR_LUCKS", 3), number("WAR_FIRST", 0));
    let (threshold, traces) = (number("WAR_THRESHOLD", 0), number("WAR_TRACE", 0) > 0);
    let (new, old) = (text("WAR_NEW", ""), text("WAR_OLD", "0-0-0"));
    let maps = text("WAR_MAPS", "Rush Puppy,Borderline,Keep Smiling,Barretar,Omega,Countdown");
    let levels: Vec<u8> = text("WAR_LEVEL", "2,3").split(',').map(|l| l.parse().expect("a level")).collect();
    let mut all: Vec<(u8, &str, u32, usize)> = Vec::new();
    for &level in &levels {
        for map in maps.split(',') {
            all.extend((first..first + lucks).flat_map(|luck| [0, 1].map(|side| (level, map, luck, side))));
        }
    }
    let (next, results) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let play = || {
        while let Some(&(level, map, luck, side)) = all.get(next.fetch_add(1, Relaxed)) {
            let Some(mut g) = two(map, 3, luck * 977) else { continue };
            // (everybody has the same people: only the war is different)
            for (i, p) in [1, 2].into_iter().enumerate() {
                g.set_ai(p, level);
                if threshold > 0 {
                    bold(&mut g, p, threshold as i32);
                }
                let war = if i == side { &new } else { &old };
                if !war.is_empty() {
                    g.ai.players[i].try_out(&format!("war={war}")).unwrap();
                }
            }
            let mut was = [[0u8; 2]; 2];
            let end = (0..minutes * MINUTE).find(|_| {
                g.step(&[]);
                for i in [0, 1].into_iter().filter(|_| traces) {
                    let is = now(&g, i as u8 + 1);
                    if is != std::mem::replace(&mut was[i], is) {
                        println!("  {map} {luck} {side}: {}", told(&g, i as u8 + 1, i == side));
                    }
                    if is[0] != 0 && g.tick % (MINUTE / 4) == 0 {
                        println!("  {map} {luck} {side}:     {}", around(&g, i as u8 + 1));
                    }
                }
                g.defeated(1) || g.defeated(2)
            });
            let [a, b] = has(&g);
            let part = |x: [i64; 2], y: [i64; 2]| [0, 1].map(|k| x[k] * 1000 / (x[k] + y[k]).max(1)).iter().sum::<i64>() / 2;
            let of_new = if side == 0 { part(a, b) } else { part(b, a) };
            let won = if end.is_some() { !g.defeated(side as u8 + 1) } else { of_new > 500 };
            let attacks = [side, 1 - side].map(|i| mind(&g, i as u8 + 1).map_or(0, |m| m.attacks));
            println!(
                "level {level}, {map}, luck {luck}, new is {}: {} after {} minutes, {} of 1000 parts, attacks {attacks:?}",
                side + 1,
                if won { "new" } else { "old" },
                g.tick / MINUTE,
                of_new
            );
            results.lock().unwrap().push((level, map, won, end.is_some(), of_new));
        }
    };
    let places = std::thread::available_parallelism().map_or(1, |n| n.get()).min(number("WAR_PLACES", 6) as usize);
    std::thread::scope(|s| (0..places).for_each(|_| drop(s.spawn(play))));
    let results = results.into_inner().unwrap();
    for level in levels {
        for map in maps.split(',').map(Some).chain([None]) {
            let of: Vec<_> = results.iter().filter(|r| r.0 == level && map.is_none_or(|m| m == r.1)).collect();
            let n = of.len().max(1) as i64;
            println!(
                "level {level}, {}: new won {} of {}, {} of them by defeat, old {} by defeat, new has {} of 1000 parts",
                map.unwrap_or("all"),
                of.iter().filter(|r| r.2).count(),
                of.len(),
                of.iter().filter(|r| r.2 && r.3).count(),
                of.iter().filter(|r| !r.2 && r.3).count(),
                of.iter().map(|r| r.4).sum::<i64>() / n
            );
        }
    }
}
