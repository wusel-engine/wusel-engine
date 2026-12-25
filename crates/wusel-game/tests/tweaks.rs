//! Gameplay options beyond the original (`Game::tweaks`) on real maps;
//! they skip silently when the game data is not installed.

use std::sync::{Arc, OnceLock};
use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Activity, Id, Kind, PileRole};
use wusel_game::game::{Command, Game, PriorityMove, Tweaks};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::rng::Rand16;

fn rules() -> Arc<wusel_game::rules::Rules> {
    static R: OnceLock<Arc<wusel_game::rules::Rules>> = OnceLock::new();
    R.get_or_init(|| Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), false).unwrap()))
        .clone()
}

fn game(map: &str, tweaks: Tweaks) -> Option<Game> {
    let d = install::find()?;
    let map = MapFile::open(&d.join(map)).ok()?;
    let mut g = Game::from_map(&map, rules()).unwrap();
    g.tweaks = tweaks;
    Some(g)
}

fn bt(name: &str) -> u16 {
    rules().names().g(&format!("BUILDING_{name}")) as u16
}

fn gd(name: &str) -> u8 {
    rules().names().g(&format!("GOOD_{name}")) as u8
}

fn place(g: &mut Game, name: &str) -> Id {
    let t = bt(name);
    let start = g.players[0].start;
    let at = Spiral::get()
        .up_to(40)
        .iter()
        .map(|e| start.offset(e.dx as i32, e.dy as i32))
        .find(|&p| g.check_build(1, t, p).is_some())
        .unwrap_or_else(|| panic!("no site for {name}"));
    g.place_finished_building(1, t, at).unwrap()
}

/// `n` units of `good` as storage piles near player 1's start.
fn give(g: &mut Game, good: u8, mut n: u32) {
    let start = g.players[0].start;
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
            && g.world.owner[i] == 1
            && g.eco_of(p) != 0
            && wusel_game::grid::DIRS.iter().all(|&(dx, dy)| g.world.pile[g.world.idx(p.offset(dx, dy))] == 0)
        {
            let k = n.min(8);
            g.create_pile(p, good, k as u8, PileRole::Storage, 0);
            n -= k;
        }
    }
    panic!("no room for goods");
}

/// Coal on its way to or lying in the smelters' input piles.
fn coal_sent(g: &Game, smelters: &[Id]) -> u32 {
    let coal = gd("COAL");
    g.entities
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Pile(p) if p.role == PileRole::Deliver && p.good == coal && smelters.contains(&p.building) => {
                Some(p.amount as u32 + p.coming as u32)
            }
            _ => None,
        })
        .sum()
}

/// Coal for twelve smelters after the first transport passes: the original
/// starts two transports of coal per pass, Transport+ one per request.
/// Also how many carriers could have gone when the coal came, and at the end.
fn coal_after(tweaks: Tweaks) -> Option<(u32, usize, usize)> {
    let mut g = game("Map/Campaign/roman01.map", tweaks)?;
    let smelters: Vec<Id> = (0..12).map(|_| place(&mut g, "SMELTIRON")).collect();
    let start = g.players[0].start;
    // One carrier for every piece, and a bed for each: whoever has none goes on strike, and then
    // the few others have to go several times, which says more about the crowd than about the rule.
    for _ in 0..120 {
        let p = g.free_cell_near(start).unwrap();
        g.spawn_settler(1, 1, p);
    }
    g.players[0].beds += 120;
    // the smelters get their workers first
    for _ in 0..500 {
        g.step(&[]);
    }
    let free = |g: &Game| g.entities.iter().filter(|e| matches!(&e.kind, Kind::Settler(s) if e.owner == 1 && e.alive && s.stype == 1 && s.home == 0 && s.is_idle() && !s.strike)).count();
    let before = free(&g);
    give(&mut g, gd("COAL"), 96);
    for _ in 0..300 {
        g.step(&[]);
    }
    Some((coal_sent(&g, &smelters), before, free(&g)))
}

#[test]
fn transport_plus_clears_the_coal_jam() {
    let Some(vanilla) = coal_after(Tweaks::default()) else {
        return;
    };
    let plus = coal_after(Tweaks { transport_plus: true, ..Tweaks::default() }).unwrap();
    let balanced = coal_after(Tweaks { transport_order: 1, ..Tweaks::default() }).unwrap();
    eprintln!("coal for twelve smelters in 300 ticks (pieces, free carriers before, after): original {vanilla:?}, Transport+ {plus:?}, balanced {balanced:?}");
    // (there are 96 pieces, both have them all on their way)
    assert!(plus.0 >= vanilla.0 * 3 / 2, "Transport+ moves more coal: {plus:?} vs {vanilla:?}");
    assert!(balanced.0 >= vanilla.0 * 3 / 2, "so does the balanced order: {balanced:?} vs {vanilla:?}");
}

#[test]
fn transport_plus_is_deterministic() {
    let run = || {
        let mut g = game("Map/Campaign/roman01.map", Tweaks { transport_plus: true, ..Tweaks::default() })?;
        for _ in 0..4 {
            place(&mut g, "SMELTIRON");
        }
        give(&mut g, gd("COAL"), 32);
        give(&mut g, gd("IRONORE"), 32);
        for _ in 0..1500 {
            g.step(&[]);
        }
        Some(g.state_hash())
    };
    let Some(a) = run() else { return };
    assert_eq!(Some(a), run());
}

/// Boards and stones that eight sites have got (or that are on their way there) after two minutes,
/// with few carriers and enough of both; where the stones are in the player's list. All of a few
/// matches together: in a single one a step more or less decides who gets the next piece.
fn boards_and_stones(order: u8, stones: Option<PriorityMove>) -> Option<(u32, u32)> {
    (0..4).map(|n| boards_and_stones_of(n, order, stones)).try_fold((0, 0), |all, one| one.map(|one| (all.0 + one.0, all.1 + one.1)))
}

fn boards_and_stones_of(chance: u32, order: u8, stones: Option<PriorityMove>) -> Option<(u32, u32)> {
    let tweaks = Tweaks { transport_order: order, transport_plus: order == 0, ..Tweaks::default() };
    let mut g = game("Map/Campaign/roman01.map", tweaks)?;
    g.rng = Rand16::new(Rand16::GAME_SEED + chance);
    let start = g.players[0].start;
    let near = Spiral::get().up_to(40).iter().map(|e| start.offset(e.dx as i32, e.dy as i32));
    let sites = near.filter_map(|p| g.place_site(1, bt("RESIDENCEBIG"), p)).take(8).count();
    assert_eq!(sites, 8);
    let carriers: Vec<Id> = g.entities.iter().filter(|e| matches!(&e.kind, Kind::Settler(s) if s.stype == 1)).map(|e| e.id).collect();
    carriers.into_iter().skip(6).for_each(|id| g.kill_entity(id, 0));
    give(&mut g, gd("BOARD"), 60);
    give(&mut g, gd("STONE"), 60);
    // (they ask for goods when somebody has come to level the ground)
    for _ in 0..8 {
        let p = g.free_cell_near(start).unwrap();
        g.spawn_settler(1, 2, p);
    }
    if let Some(to) = stones {
        g.apply(1, &Command::MoveTransportPriority { player: 1, good: gd("STONE"), to });
    }
    for _ in 0..1700 {
        g.step(&[]);
    }
    let sites: Vec<_> = g.entities.iter().filter_map(|e| g.entities.building(e.id)?.site.as_ref()).collect();
    let sent = |k: usize| sites.iter().map(|s| u32::from(s.consumed[k]) + g.entities.pile(s.piles[k]).map_or(0, |p| u32::from(p.amount + p.coming))).sum();
    Some((sent(0), sent(1)))
}

/// With few carriers and many sites nobody waits until all boards are there before the first stone
/// comes: neither with Transport+, where the goods take turns, nor in the balanced order. (Where so
/// few are free that they do not reach the second good, Transport+ begins with the first one again.)
#[test]
fn boards_and_stones_come_side_by_side() {
    for (order, (name, most)) in [("Transport+", 15), ("balanced", 6)].into_iter().enumerate() {
        let Some((boards, stones)) = boards_and_stones(order as u8, None) else { return };
        println!("boards and stones after two minutes, {name}: {boards} and {stones}");
        assert!(stones * most > boards && boards * 6 > stones && boards + stones > 40, "{name}: {boards} and {stones}");
    }
}

#[test]
fn what_the_player_moves_up_is_carried_more() {
    let Some((_, last)) = boards_and_stones(1, Some(PriorityMove::Bottom)) else { return };
    let (_, first) = boards_and_stones(1, Some(PriorityMove::Top)).unwrap();
    println!("stones after two minutes: {first} as the first good, {last} as the last one");
    assert!(first > last);
}

#[test]
fn balanced_transports_are_deterministic_and_saved() {
    let new = || {
        let mut g = game("Map/Campaign/roman01.map", Tweaks { transport_order: 1, ..Tweaks::default() })?;
        for _ in 0..4 {
            place(&mut g, "SMELTIRON");
        }
        give(&mut g, gd("COAL"), 32);
        give(&mut g, gd("IRONORE"), 32);
        Some(g)
    };
    let Some(mut a) = new() else { return };
    let mut b = new().unwrap();
    for t in 0..1500 {
        a.step(&[]);
        b.step(&[]);
        // (while some still wait)
        if t % 250 == 100 {
            let bytes = bincode::serialize(&b).unwrap();
            b = bincode::deserialize(&bytes).unwrap();
            b.rebuild_derived(rules());
        }
    }
    assert_eq!(a.state_hash(), b.state_hash());
}

/// Soldiers that got a destination from one move order of 150.
fn moved_of_150(tweaks: Tweaks) -> Option<usize> {
    let mut g = game("Map/Multiplayer/Issos Brawl.map", tweaks)?;
    let start = g.players[0].start;
    let army: Vec<Id> = (0..150)
        .map(|_| {
            let p = g.free_cell_near(start.offset(0, 6)).unwrap();
            let id = g.spawn_settler(1, 31, p).unwrap();
            g.make_unit(id);
            id
        })
        .collect();
    let to = start.offset(12, 12);
    g.step(&[(1, Command::MoveUnits { player: 1, ids: army.clone(), to, flags: 0 })]);
    Some(army.iter().filter(|&&id| g.unit(id).is_some_and(|u| u.dest.is_some())).count())
}

#[test]
fn big_selection_orders_all_units() {
    let Some(vanilla) = moved_of_150(Tweaks::default()) else {
        return;
    };
    assert_eq!(vanilla, 100, "the original orders 100 units at most");
    let big = moved_of_150(Tweaks { big_selection: true, ..Tweaks::default() }).unwrap();
    assert_eq!(big, 150);
}

#[test]
fn settler_limit_rises() {
    let count = |g: &Game| g.entities.iter().filter(|e| e.owner == 1 && e.alive && matches!(e.kind, Kind::Settler(_))).count();
    // a residence stops releasing carriers at the limit
    let released = |settler_limit: u8, there: usize| -> Option<usize> {
        let mut g = game("Map/Campaign/roman01.map", Tweaks { settler_limit, ..Tweaks::default() })?;
        let home = place(&mut g, "RESIDENCESMALL");
        // that many settlers are there already
        let cells = (0..g.world.h).flat_map(|y| (0..g.world.w).map(move |x| Pos::new(x, y)));
        let mut free: Vec<Pos> = cells.filter(|&p| g.world.free(p)).collect();
        let start = g.players[0].start;
        free.sort_by_key(|p| p.dist(start));
        // (not at the door of the residence)
        for p in free.into_iter().skip(200) {
            if count(&g) >= there {
                break;
            }
            g.spawn_settler(1, 1, p);
        }
        assert!(count(&g) >= there && g.entities.building(home).is_some());
        for _ in 0..57 * 12 {
            g.step(&[]);
        }
        Some(count(&g))
    };
    let Some(vanilla) = released(0, 2495) else {
        return;
    };
    let more = released(1, 2495).unwrap();
    // beyond four times the original's
    let none = released(3, 10_000).unwrap();
    eprintln!("settlers: original {vanilla}, twice the limit {more}, no limit {none}");
    assert!(vanilla <= 2500, "{vanilla}");
    assert!(more > vanilla && more <= 2505, "{more}");
    assert!(none > 10_000 && none <= 10_010, "{none}");
}

/// The other amounts that ended where the original's memory did are lifted together with the
/// settlers: sites to be levelled, sites that go first, carriers kept back from other work.
#[test]
fn other_limits_rise_with_the_settlers() {
    let seen = |settler_limit: u8| -> Option<[usize; 3]> {
        let mut g = game("Map/Multiplayer/Issos Brawl.map", Tweaks { settler_limit, ..Tweaks::default() })?;
        let (start, hut) = (g.players[0].start, bt("WOODCUTTERHUT"));
        let near: Vec<Pos> = Spiral::get().up_to(60).iter().map(|e| start.offset(e.dx.into(), e.dy.into())).collect();
        // one that has to be levelled, after as many as the original allows
        let uneven = near.iter().copied().find(|&p| g.check_build(1, hut, p).is_some_and(|c| c.cost > 1)).expect("no uneven place");
        g.players[0].levelling_sites = 30;
        let uneven = g.place_site(1, hut, uneven).is_some();
        g.players[0].levelling_sites = 0;
        let sites: Vec<Id> = near.iter().filter_map(|&p| g.place_site(1, hut, p)).take(12).collect();
        assert_eq!(sites.len(), 12);
        for &id in &sites {
            g.step(&[(1, Command::SitePriority { id })]);
        }
        let first = sites.iter().filter(|&&id| g.entities.building(id).is_some_and(|b| b.priority)).count();
        let free: Vec<Pos> = near.iter().copied().filter(|&p| g.world.free(p)).take(1200).collect();
        for &p in &free {
            g.spawn_settler(1, 1, p).unwrap();
        }
        g.step(&[(1, Command::SetMinCarriers { player: 1, count: 1100 })]);
        Some([uneven.into(), first, g.players[0].min_carriers.into()])
    };
    let Some(vanilla) = seen(0) else { return };
    assert_eq!(vanilla, [0, 10, 999]);
    assert_eq!([1, 3].map(|limit| seen(limit).unwrap()), [[1, 12, 1100]; 2]);
}

/// Carriers fill a path that goes round in a ring, each on their way to a place
/// further on: how many steps they make in a minute.
fn steps_in_a_ring(tweaks: Tweaks) -> Option<usize> {
    let mut g = game("Map/Multiplayer/Issos Brawl.map", tweaks)?;
    let start = g.players[0].start;
    let cells = |middle: Pos, radius: usize| Spiral::get().up_to(radius).iter().map(move |e| middle.offset(e.dx as i32, e.dy as i32)).collect::<Vec<_>>();
    let middle = cells(start, 40).into_iter().find(|&p| cells(p, 4).into_iter().all(|q| g.world.free(q)))?;
    // round the ring, corner after corner
    let mut ring = Vec::new();
    let mut p = (0..3).fold(middle, |p, _| p.step(4));
    for d in 0..6 {
        for _ in 0..3 {
            ring.push(p);
            p = p.step(d);
        }
    }
    for c in cells(middle, 4).into_iter().filter(|c| !ring.contains(c)) {
        let i = g.world.idx(c);
        g.world.flags[i] |= wusel_game::world::flag::BLOCKED;
    }
    g.rebuild_tiling();
    let people: Vec<Id> = ring.iter().map(|&p| g.spawn_settler(1, 1, p).unwrap()).collect();
    for (i, &id) in people.iter().enumerate() {
        g.start_activity(id, Activity::GoTo { to: ring[(i + 7) % ring.len()], enter: false });
    }
    let mut steps = 0;
    for _ in 0..14 * 60 {
        let place = |g: &Game| people.iter().map(|&id| g.entities.get(id).unwrap().pos).collect::<Vec<_>>();
        let before = place(&g);
        g.step(&[]);
        steps += place(&g).iter().zip(before).filter(|(a, b)| **a != *b).count();
    }
    Some(steps)
}

#[test]
fn people_make_way() {
    let Some(vanilla) = steps_in_a_ring(Tweaks::default()) else {
        return;
    };
    let steps = steps_in_a_ring(Tweaks { make_way: true, ..Tweaks::default() }).unwrap();
    eprintln!("steps in a full ring: original {vanilla}, making way {steps}");
    assert_eq!(vanilla, 0, "in the original they stand there for ever");
    assert!(steps > 0);
}

/// People without work who stand close together go apart, one step after the length of their
/// animation at the earliest, and nobody goes back to where he stood.
#[test]
fn who_steps_aside_looks_about_again_after_his_animation() {
    let Some(mut g) = game("Map/Multiplayer/Issos Brawl.map", Tweaks::default()) else {
        return;
    };
    let start = g.players[0].start;
    let cells = |middle: Pos, radius: usize| Spiral::get().up_to(radius).iter().map(move |e| middle.offset(e.dx as i32, e.dy as i32)).collect::<Vec<_>>();
    let middle = cells(start, 40).into_iter().find(|&p| cells(p, 8).into_iter().all(|q| g.world.free(q) && g.world.owner_at(q) == 1)).unwrap();
    let people: Vec<Id> = cells(middle, 2).into_iter().filter_map(|p| g.spawn_settler(1, 1, p)).collect();
    let idle = |g: &Game, id: Id| matches!(g.entities.settler(id), Some(s) if matches!(s.activity, Activity::Idle));
    let part = g.rules().names().g("C_WALK");
    let pause = (0..6).map(|d| g.rules().frames(g.entities.get(people[0]).unwrap().tribe, part, d) - 1).min().unwrap();
    let mut last: Vec<(Pos, Option<u32>)> = people.iter().map(|&id| (g.entities.get(id).unwrap().pos, None)).collect();
    let mut gaps = Vec::new();
    for t in 0..400u32 {
        g.step(&[]);
        for (&id, l) in people.iter().zip(&mut last) {
            let pos = g.entities.get(id).unwrap().pos;
            if !idle(&g, id) {
                l.1 = None;
            } else if pos != l.0 {
                gaps.extend(l.1.map(|b| t - b));
                l.1 = Some(t);
            }
            l.0 = pos;
        }
    }
    eprintln!("{} people, pauses {gaps:?}, at least {pause}", people.len());
    assert!(gaps.len() > 5 && pause > 8);
    assert!(gaps.iter().all(|&g| g >= pause));
}

/// `each` carriers come from either side of a lane one cell wide and want to get to its other
/// end: after how many ticks the last of them is there (at most two minutes).
fn through_a_lane(each: usize, tweaks: Tweaks) -> Option<Option<u32>> {
    let mut g = game("Map/Multiplayer/Issos Brawl.map", tweaks)?;
    let start = g.players[0].start;
    let cells = |middle: Pos, radius: usize| Spiral::get().up_to(radius).iter().map(move |e| middle.offset(e.dx as i32, e.dy as i32)).collect::<Vec<_>>();
    let middle = cells(start, 40).into_iter().find(|&p| cells(p, 10).into_iter().all(|q| g.world.free(q) && g.world.owner_at(q) == 1))?;
    let at = |x: i32| middle.offset(x, 0);
    for c in cells(middle, 5).into_iter().filter(|c| c.y != middle.y) {
        let i = g.world.idx(c);
        g.world.flags[i] |= wusel_game::world::flag::BLOCKED;
    }
    g.rebuild_tiling();
    let mut people = Vec::new();
    for i in 0..each as i32 {
        for side in [-1, 1] {
            let to = at(-side * (9 - i));
            let id = g.spawn_settler(1, 1, at(side * (2 + i))).unwrap();
            g.start_activity(id, Activity::GoTo { to, enter: false });
            people.push((id, side));
        }
    }
    let through = |g: &Game, &(id, side): &(Id, i32)| (g.entities.get(id).unwrap().pos.x - middle.x) * -side > 5;
    Some((0..14 * 120).find(|_| {
        g.step(&[]);
        people.iter().all(|p| through(&g, p))
    }))
}

#[test]
fn people_who_meet_in_a_lane_get_past_each_other() {
    for each in [1, 2, 4] {
        let Some(vanilla) = through_a_lane(each, Tweaks::default()) else {
            return;
        };
        let way = through_a_lane(each, Tweaks { make_way: true, ..Tweaks::default() }).unwrap();
        eprintln!("{each} from either side: original {vanilla:?} ticks, making way {way:?}");
        assert!(vanilla.is_some() && way.is_some());
    }
}
