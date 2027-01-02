//! Gameplay options beyond the original (`Game::tweaks`) on real maps;
//! they skip silently when the game data is not installed.

use std::sync::{Arc, OnceLock};
use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Activity, Id, Kind, PileRole};
use wusel_game::game::{Command, Game, LIMIT_GROWS, PriorityMove, Tweaks};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::haul::JAM;
use wusel_game::rng::Rand16;

fn rules() -> Arc<wusel_game::rules::Rules> {
    static R: OnceLock<Arc<wusel_game::rules::Rules>> = OnceLock::new();
    R.get_or_init(|| Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), false).unwrap()))
        .clone()
}

fn game(map: &str, tweaks: Tweaks) -> Option<Game> {
    let d = install::find()?;
    let map = MapFile::open(&d.join(map)).inspect_err(|e| eprintln!("skipped: {map}: {e}")).ok()?;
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

/// So many smelters, somebody at work in each of them, and a crowd of carriers.
fn smelters(tweaks: Tweaks, n: usize) -> Option<(Game, Vec<Id>)> {
    let mut g = game("Map/Campaign/roman01.map", tweaks)?;
    let smelters: Vec<Id> = (0..n).map(|_| place(&mut g, "SMELTIRON")).collect();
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
    Some((g, smelters))
}

/// Coal for twelve smelters after the first transport passes: the original
/// starts two transports of coal per pass, Transport+ one per request.
/// Also how many carriers could have gone when the coal came, and at the end.
fn coal_after(tweaks: Tweaks) -> Option<(u32, usize, usize)> {
    let (mut g, smelters) = smelters(tweaks, 12)?;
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

/// Pieces of coal that began their way in each pass, and how many were wanted and lay ready before it:
/// twelve smelters, 96 pieces. On the way the match is saved and loaded.
fn coal_by_pass(transport_order: u8) -> Option<Vec<(u32, u32)>> {
    let (mut g, smelters) = smelters(Tweaks { transport_order, ..Tweaks::default() }, 12)?;
    give(&mut g, gd("COAL"), 96);
    let mut passes = Vec::new();
    for n in 0..40 {
        if n == 5 {
            let bytes = bincode::serialize(&g).unwrap();
            g = bincode::deserialize(&bytes).unwrap();
            g.rebuild_derived(rules());
        }
        // (what was sent is there or comes: without ore hardly anybody burns any)
        let before = coal_sent(&g, &smelters);
        for _ in 0..16 {
            g.step(&[]);
        }
        passes.push((coal_sent(&g, &smelters).saturating_sub(before), 96 - before));
    }
    Some(passes)
}

/// More than thirty open transports of a good: twice as many begin, and so on. A savegame from before
/// that rule (nothing said about it) keeps the two pieces of coal in a pass.
#[test]
fn the_limit_grows_with_the_jam() {
    let Some(original) = coal_by_pass(0) else { return };
    let grows = coal_by_pass(LIMIT_GROWS).unwrap();
    println!("coal sent in each pass of those that were open: original {original:?}, growing {grows:?}");
    assert!(original.iter().all(|(sent, _)| *sent <= 2), "{original:?}");
    assert!(grows.iter().all(|(sent, open)| *sent <= 2 * open.div_ceil(JAM).max(1)), "{grows:?}");
    assert!(grows.iter().any(|(sent, _)| *sent > 2), "{grows:?}");
    let soon = |passes: &[(u32, u32)]| passes[..15].iter().map(|p| p.0).sum::<u32>();
    assert!(soon(&grows) >= soon(&original) * 3 / 2, "{original:?} {grows:?}");
}

/// Where nothing is jammed the match is the original's to the last bit.
#[test]
fn without_a_jam_the_limit_is_the_original_one() {
    let run = |transport_order| {
        let (mut g, _) = smelters(Tweaks { transport_order, ..Tweaks::default() }, 3)?;
        give(&mut g, gd("COAL"), 24);
        give(&mut g, gd("IRONORE"), 24);
        for _ in 0..1500 {
            g.step(&[]);
        }
        g.tweaks.transport_order = 0;
        Some(g.state_hash())
    };
    let Some(original) = run(0) else { return };
    assert_eq!(Some(original), run(LIMIT_GROWS));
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
    let sites: Vec<Id> = near.filter_map(|p| g.place_site(1, bt("RESIDENCEBIG"), p)).take(8).collect();
    assert_eq!(sites.len(), 8);
    let carriers: Vec<Id> = g.entities.iter().filter(|e| matches!(&e.kind, Kind::Settler(s) if s.stype == 1)).map(|e| e.id).collect();
    carriers.into_iter().skip(6).for_each(|id| g.kill_entity(id, 0));
    give(&mut g, gd("BOARD"), 60);
    give(&mut g, gd("STONE"), 60);
    // (they ask for goods when most of the ground is level)
    for _ in 0..64 {
        let p = g.free_cell_near(start).unwrap();
        g.spawn_settler(1, 2, p);
    }
    if let Some(to) = stones {
        g.apply(1, &Command::MoveTransportPriority { player: 1, good: gd("STONE"), to });
    }
    let asks = |g: &Game| sites.iter().all(|id| g.entities.building(*id).and_then(|b| b.site.as_ref()).is_some_and(|s| s.stage > 2));
    let waited = (0..6000).find(|_| {
        g.step(&[]);
        asks(&g)
    });
    assert!(waited.is_some(), "somewhere nobody levels the ground");
    for _ in 0..1700 {
        g.step(&[]);
    }
    let sites: Vec<_> = sites.iter().filter_map(|id| g.entities.building(*id)?.site.as_ref()).collect();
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
    same_twice_and_loaded(|| {
        let mut g = game("Map/Campaign/roman01.map", Tweaks { transport_order: 1, ..Tweaks::default() })?;
        for _ in 0..4 {
            place(&mut g, "SMELTIRON");
        }
        give(&mut g, gd("COAL"), 32);
        give(&mut g, gd("IRONORE"), 32);
        Some(g)
    });
}

#[test]
fn a_limit_that_grows_is_deterministic_and_saved() {
    same_twice_and_loaded(|| {
        let (mut g, _) = smelters(Tweaks { transport_order: LIMIT_GROWS, ..Tweaks::default() }, 6)?;
        give(&mut g, gd("COAL"), 48);
        give(&mut g, gd("IRONORE"), 48);
        Some(g)
    });
}

fn same_twice_and_loaded(new: impl Fn() -> Option<Game>) {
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

/// Two wounded soldiers come to a healer whose working area was moved: whether each of them is
/// well some time later, and how far from that place.
fn from_the_place(tweaks: Tweaks) -> Option<Vec<(bool, usize)>> {
    let mut g = game("Map/Campaign/roman01.map", tweaks)?;
    let start = g.players[0].start;
    for e in Spiral::get().up_to(6).iter().filter(|e| e.dy > 2).take(4) {
        let p = start.offset(e.dx as i32, e.dy as i32);
        if g.world.free(p) {
            g.spawn_settler(1, 1, p);
        }
    }
    let hut = place(&mut g, "HEALERHUT");
    (0..2000).find(|_| {
        g.step(&[]);
        g.entities.building(hut).unwrap().worker_inside
    })?;
    let at = g.entities.get(hut).unwrap().pos;
    let area = g.free_cell_near(at.offset(12, 12)).unwrap();
    g.step(&[(1, Command::SetWorkArea { id: hut, at: area })]);
    let wounded: Vec<Id> = [2, -2].map(|d| {
        let cell = g.free_cell_near(area.offset(d, 0)).unwrap();
        let id = g.spawn_settler(1, 29, cell).unwrap();
        g.make_unit(id);
        id
    }).to_vec();
    let all = g.entities.get(wounded[0]).unwrap().health;
    for &id in &wounded {
        g.entities.get_mut(id).unwrap().health = all / 4;
    }
    // (a healer looks at a few cells at a time: a whole round takes some thousand ticks)
    let well = |g: &Game, id: Id| g.entities.get(id).unwrap().health == all;
    let healed = (0..10_000).find(|_| {
        g.step(&[]);
        wounded.iter().all(|&id| well(&g, id))
    });
    for _ in 0..600 {
        g.step(&[]);
    }
    eprintln!("both are well after {healed:?} ticks");
    Some(wounded.iter().map(|&id| (well(&g, id), g.entities.get(id).unwrap().pos.dist(area) as usize)).collect())
}

/// In the original the healed one stays where he was healed, and the next one may wait beside him for
/// ever.
#[test]
fn the_healed_go_where_they_are_sent() {
    let Some(original) = from_the_place(Tweaks::default()) else { return };
    let leave = from_the_place(Tweaks { healed_leave: true, ..Tweaks::default() }).unwrap();
    eprintln!("well, and how far from the place: original {original:?}, with the option {leave:?}");
    assert!(original.iter().any(|p| p.0) && original.iter().all(|&(well, d)| !well || d > 5));
    assert!(leave.iter().all(|&(well, d)| well && d <= 3));
}

#[test]
fn houses_get_better_by_themselves() {
    let after = |houses_heal| {
        let mut g = game("Map/Campaign/roman01.map", Tweaks { houses_heal, ..Tweaks::default() })?;
        let (hurt, whole) = (place(&mut g, "SAWMILL"), place(&mut g, "SAWMILL"));
        let (now, all) = g.house_health(hurt).unwrap();
        assert_eq!(now, all, "a new house has no damage");
        g.entities.get_mut(hurt).unwrap().health -= 20;
        let mut seen = Vec::new();
        for _ in 0..3 {
            for _ in 0..450 {
                g.step(&[]);
            }
            seen.push(all - g.house_health(hurt).unwrap().0);
        }
        assert_eq!(g.house_health(whole), Some((all, all)), "never more than all");
        Some(seen)
    };
    let Some(original) = after(false) else { return };
    assert_eq!(original, [20, 20, 20]);
    assert_eq!(after(true).unwrap(), [10, 0, 0]);
}

/// A site of player 1 is built to its end, with builders and material at hand.
fn build(g: &mut Game, id: Id) {
    let start = g.players[0].start;
    for _ in 0..4 {
        let p = g.free_cell_near(start).unwrap();
        g.spawn_settler(1, 3, p);
    }
    for _ in 0..12_000 {
        g.step(&[]);
        let Some(s) = g.entities.building(id).unwrap().site.clone() else { return };
        for k in (0..3).filter(|&k| s.piles[k] != 0) {
            g.entities.pile_mut(s.piles[k]).unwrap().amount = (s.cost[k] - s.consumed[k]).min(8);
        }
    }
    panic!("not finished");
}

/// What is set while a house is a building site holds when it is finished.
#[test]
fn houses_are_set_up_while_they_are_built() {
    let set_up = |site_settings| {
        let mut g = game("Map/Multiplayer/Arena.map", Tweaks { site_settings, ..Tweaks::default() })?;
        let target = place(&mut g, "MARKETPLACE");
        let mut site = |name: &str| {
            let (t, start) = (bt(name), g.players[0].start);
            let fits = |p: &Pos| g.world.inside(*p) && g.check_build(1, t, *p).is_some_and(|c| c.cost == 1);
            let at = Spiral::get().up_to(50).iter().map(|e| start.offset(e.dx as i32, e.dy as i32)).find(fits).unwrap_or_else(|| panic!("no place for {name}"));
            (g.place_site(1, t, at).unwrap(), at)
        };
        let ((hall, _), (market, _), (store, _), (hut, at)) = (site("VEHICLEHALL"), site("MARKETPLACE"), site("STORAGEAREA"), site("WOODCUTTERHUT"));
        let (cart, board) = (wusel_game::vehicle::vt::CART, gd("BOARD"));
        let orders = [
            Command::WorkshopOrder { id: hall, vtype: cart, delta: 2 },
            Command::SetTradeTarget { id: market, target },
            // (without end: a number gets smaller as soon as the market sends something)
            Command::SetTradeOrder { id: market, good: board, count: 100 },
            Command::SetStorageAccept { id: store, good: board, on: true },
            Command::SetWorkArea { id: hut, at: at.offset(4, 4) },
        ];
        g.step(&orders.map(|o| (1, o)));
        // (and a while in which nobody has forgotten it)
        for _ in 0..200 {
            g.step(&[]);
        }
        for id in [hall, market, store, hut] {
            build(&mut g, id);
        }
        g.step(&[]);
        let trade = g.trade_state(market).map_or((0, 0), |t| (t.target, t.leave[usize::from(board)]));
        let made = g.workshop(hall).map_or(0, |w| w.orders[usize::from(cart)]);
        let stored = g.entities.building(store).unwrap().accept & 1 << board != 0;
        let area = g.entities.building(hut).unwrap().work_center;
        assert!(trade.0 == 0 || trade.0 == target);
        Some((trade.0 == target, trade.1, made, stored, area))
    };
    let Some(original) = set_up(false) else { return };
    assert_eq!(original, (false, 0, 0, true, (4, 4)), "these two were always kept");
    assert_eq!(set_up(true).unwrap(), (true, 100, 2, true, (4, 4)));
}

/// Which tools a smith makes one after the other: a saw and two hammers are ordered, axes without
/// end, and then the hammers are moved to the front.
fn tools_made(tool_line: bool) -> Option<Vec<u8>> {
    let mut g = game("Map/Campaign/roman01.map", Tweaks { tool_line, ..Tweaks::default() })?;
    let smith = place(&mut g, "TOOLSMITH");
    let [saw, hammer, axe] = ["SAW", "HAMMER", "AXE"].map(gd);
    let order = |good, count| (1, Command::SetToolOrder { player: 1, good, count });
    g.step(&[order(axe, 100), order(saw, 2), order(hammer, 2)]);
    if tool_line {
        assert_eq!(g.players[0].tool_line(), [saw, hammer]);
    }
    g.step(&[(1, Command::MoveToolOrder { player: 1, good: hammer, to: PriorityMove::Top })]);
    let mut made = Vec::new();
    let mut before = [0; 3];
    for t in 0..20_000 {
        if t % 400 == 0 {
            for good in ["IRONBAR", "COAL"] {
                give(&mut g, gd(good), 2);
            }
        }
        g.step(&[]);
        let now = [saw, hammer, axe].map(|good| g.players[0].produced.get(usize::from(good)).copied().unwrap_or(0));
        for (k, good) in [saw, hammer, axe].into_iter().enumerate() {
            made.extend((before[k]..now[k]).map(|_| good));
        }
        before = now;
        if made.len() >= 6 {
            break;
        }
    }
    assert!(made.len() >= 6, "{made:?}, {:?}", g.why_idle(smith));
    Some(made.into_iter().map(|g| if g == saw { b's' } else if g == hammer { b'h' } else { b'a' }).collect())
}

#[test]
fn tools_are_made_in_the_order_the_player_wants() {
    let Some(original) = tools_made(false) else { return };
    let line = tools_made(true).unwrap();
    let text = |made: &[u8]| String::from_utf8(made.to_vec()).unwrap();
    eprintln!("original {}, in line {}", text(&original), text(&line));
    assert_eq!(text(&line), "hhssaa");
    assert!(!text(&original).starts_with("hh"), "one of each in turns");
}

/// Three pioneers on a way across nobody's land, whose second half has been ordered while they
/// worked on the first: which cells of the two lines are player 1's in the end.
#[test]
fn pioneers_take_a_way() {
    let Some(mut g) = game("Map/Multiplayer/Arena.map", Tweaks { pioneer_ways: true, ..Tweaks::default() }) else { return };
    let start = g.players[0].start;
    let sector = |g: &Game, p: Pos| g.tiling.as_ref().unwrap().sector(&g.world, p);
    let home = sector(&g, g.free_cell_near(start).unwrap());
    let line = |a: Pos, b: Pos| {
        let n = a.dist(b);
        (0..=n).map(|k| Pos::new(a.x + (b.x - a.x) * k / n, a.y + (b.y - a.y) * k / n)).collect::<Vec<_>>()
    };
    // open land from the border on, straight on and then round a corner
    let open = |g: &Game, p: Pos| {
        let near = Spiral::get().up_to(1).iter().map(|e| p.offset(e.dx as i32, e.dy as i32));
        near.into_iter().all(|c| g.world.inside(c) && g.world.free(c) && sector(g, c) == home && [0, 1].contains(&g.world.owner_at(c)))
    };
    let cells = Spiral::get().up_to(60).iter().map(|e| start.offset(e.dx as i32, e.dy as i32));
    let way = cells.into_iter().filter(|&a| open(&g, a) && g.world.owner_at(a) == 1).find_map(|a| {
        let dirs = [(14, 0), (0, 14), (-14, 0), (0, -14)];
        dirs.iter().enumerate().find_map(|(i, d)| {
            let (b, turn) = (a.offset(d.0, d.1), dirs[(i + 1) % 4]);
            let c = b.offset(turn.0 / 2, turn.1 / 2);
            let free = |p: &Pos| open(&g, *p);
            let new = g.world.inside(c) && g.world.owner_at(b) == 0 && g.world.owner_at(c) == 0;
            (new && line(a, b).iter().all(free) && line(b, c).iter().all(free)).then_some([a, b, c])
        })
    });
    let [a, b, c] = way.expect("open land at the border");
    let ids: Vec<Id> = (0..3).map(|_| g.free_cell_near(a).and_then(|p| g.spawn_settler(1, 47, p)).unwrap()).collect();
    let owned = |g: &Game| line(a, b).into_iter().chain(line(b, c)).filter(|&p| g.world.owner_at(p) == 1).count();
    let aside = |g: &Game| {
        let near = Spiral::get().up_to(7).iter().map(|e| b.offset(e.dx as i32, e.dy as i32));
        near.filter(|p| line(a, b).iter().chain(&line(b, c)).all(|q| q.dist(*p) > 4) && g.world.owner_at(*p) == 1).count()
    };
    let (before, aside_before) = (owned(&g), aside(&g));
    g.step(&[(1, Command::PioneerWay { player: 1, ids: ids.clone(), to: b })]);
    for _ in 0..100 {
        g.step(&[]);
    }
    g.step(&[(1, Command::PioneerWay { player: 1, ids: ids.clone(), to: c })]);
    let done = (0..20_000).find(|_| {
        g.step(&[]);
        ids.iter().all(|&id| g.specialists.units.get(&id).is_none())
    });
    let all = line(a, b).len() + line(b, c).len();
    eprintln!("{before} → {} of {all} cells, done after {done:?}", owned(&g));
    assert!(done.is_some(), "they come to an end");
    assert_eq!(owned(&g), all);
    assert_eq!(aside(&g), aside_before, "nothing but the way");
}

/// New priests go to the place the player has set for them.
#[test]
fn priests_go_to_their_place() {
    let gone = |priests_place| {
        let mut g = game("Map/Multiplayer/Arena.map", Tweaks { priests_place, ..Tweaks::default() })?;
        let temple = place(&mut g, "BIGTEMPLE");
        let at = g.entities.get(temple).unwrap().pos;
        let to = Spiral::get().up_to(25).iter().rev().map(|e| at.offset(e.dx as i32, e.dy as i32)).find_map(|p| g.work_center(temple, p)).unwrap();
        g.step(&[(1, Command::SetWorkArea { id: temple, at: to })]);
        let priests = |g: &Game| -> Vec<Pos> { g.entities.iter().filter(|e| e.alive && g.entities.settler(e.id).is_some_and(|s| s.stype == 45)).map(|e| e.pos).collect() };
        for _ in 0..1500 {
            g.step(&[]);
        }
        let all = priests(&g);
        assert!(!all.is_empty(), "somebody came out");
        Some(all.iter().filter(|p| p.dist(to) <= 6).count() * 2 >= all.len())
    };
    let Some(original) = gone(false) else { return };
    assert_eq!((original, gone(true)), (false, Some(true)));
}
