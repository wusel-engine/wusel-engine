//! Gameplay options beyond the original (`Game::tweaks`) on real maps;
//! they skip silently when the game data is not installed.

use std::sync::{Arc, OnceLock};
use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Activity, Id, Kind, PileRole};
use wusel_game::game::{Command, Game, PriorityMove, Tweaks};
use wusel_game::grid::{Pos, Spiral};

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
fn coal_after(tweaks: Tweaks) -> Option<u32> {
    let mut g = game("Map/Campaign/roman01.map", tweaks)?;
    let smelters: Vec<Id> = (0..12).map(|_| place(&mut g, "SMELTIRON")).collect();
    let start = g.players[0].start;
    for _ in 0..80 {
        let p = g.free_cell_near(start).unwrap();
        g.spawn_settler(1, 1, p);
    }
    // the smelters get their workers first
    for _ in 0..500 {
        g.step(&[]);
    }
    give(&mut g, gd("COAL"), 96);
    for _ in 0..300 {
        g.step(&[]);
    }
    Some(coal_sent(&g, &smelters))
}

#[test]
fn transport_plus_clears_the_coal_jam() {
    let Some(vanilla) = coal_after(Tweaks::default()) else {
        return;
    };
    let plus = coal_after(Tweaks { transport_plus: true, ..Tweaks::default() }).unwrap();
    let balanced = coal_after(Tweaks { transport_order: 1, ..Tweaks::default() }).unwrap();
    eprintln!("coal for twelve smelters in 300 ticks: original {vanilla}, Transport+ {plus}, balanced {balanced}");
    // (there are 96 pieces, both have them all on their way)
    assert!(plus >= vanilla * 3 / 2, "Transport+ moves more coal: {plus} vs {vanilla}");
    assert!(balanced >= vanilla * 3 / 2, "so does the balanced order: {balanced} vs {vanilla}");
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
/// with few carriers and enough of both; where the stones are in the player's list.
fn boards_and_stones(order: u8, stones: Option<PriorityMove>) -> Option<(u32, u32)> {
    let tweaks = Tweaks { transport_order: order, transport_plus: order == 0, ..Tweaks::default() };
    let mut g = game("Map/Campaign/roman01.map", tweaks)?;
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
/// comes: neither with Transport+, where the goods take turns, nor in the balanced order.
#[test]
fn boards_and_stones_come_side_by_side() {
    for (order, name) in ["Transport+", "balanced"].into_iter().enumerate() {
        let Some((boards, stones)) = boards_and_stones(order as u8, None) else { return };
        println!("boards and stones after two minutes, {name}: {boards} and {stones}");
        assert!(stones * 6 > boards && boards * 6 > stones && boards + stones > 10, "{name}: {boards} and {stones}");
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

/// Two wounded soldiers come to a healer whose working area was moved: how far from that place each
/// of them is some time after both are well.
fn from_the_place(tweaks: Tweaks) -> Option<Vec<usize>> {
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
    let well = g.entities.get(wounded[0]).unwrap().health;
    for &id in &wounded {
        g.entities.get_mut(id).unwrap().health = well / 4;
    }
    let healed = (0..4000).find(|_| {
        g.step(&[]);
        wounded.iter().all(|&id| g.entities.get(id).unwrap().health == well)
    });
    assert!(healed.is_some(), "both are cured");
    for _ in 0..600 {
        g.step(&[]);
    }
    Some(wounded.iter().map(|&id| g.entities.get(id).unwrap().pos.dist(area) as usize).collect())
}

#[test]
fn the_healed_go_where_they_are_sent() {
    let Some(original) = from_the_place(Tweaks::default()) else { return };
    let leave = from_the_place(Tweaks { healed_leave: true, ..Tweaks::default() }).unwrap();
    eprintln!("from the place: original {original:?}, with the option {leave:?}");
    assert!(original.iter().any(|&d| d > 5), "in the original the last one stays at the hut");
    assert!(leave.iter().all(|&d| d <= 3));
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
            Command::SetTradeOrder { id: market, good: board, count: 7 },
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
    assert_eq!(set_up(true).unwrap(), (true, 7, 2, true, (4, 4)));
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

/// A cart has to get through a hundred soldiers who stand close together in a valley: when it is
/// on the other side (at most three minutes).
fn cart_through_a_crowd(tweaks: Tweaks) -> Option<Option<u32>> {
    let mut g = game("Map/Multiplayer/Issos Brawl.map", tweaks)?;
    let start = g.players[0].start;
    let cells = |middle: Pos, radius: usize| Spiral::get().up_to(radius).iter().map(move |e| middle.offset(e.dx as i32, e.dy as i32)).collect::<Vec<_>>();
    let middle = cells(start, 60).into_iter().find(|&p| cells(p, 14).into_iter().all(|q| g.world.inside(q) && g.world.free(q)))?;
    // a lane nine cells wide
    for c in cells(middle, 13).into_iter().filter(|c| (5..=6).contains(&(c.y - middle.y).abs())) {
        let i = g.world.idx(c);
        g.world.flags[i] |= wusel_game::world::flag::BLOCKED;
    }
    g.rebuild_tiling();
    for c in cells(middle, 6).into_iter().filter(|c| (c.y - middle.y).abs() <= 4) {
        let id = g.spawn_settler(1, 29, c).unwrap();
        g.make_unit(id);
    }
    let cart = g.add_vehicle(1, wusel_game::vehicle::vt::CART, middle.offset(-11, 0), -1)?;
    let to = middle.offset(11, 0);
    g.step(&[(1, Command::MoveVehicles { player: 1, ids: vec![cart], to })]);
    Some((0..14 * 180).find(|_| {
        g.step(&[]);
        g.entities.get(cart).is_some_and(|e| e.pos.x > middle.x + 7)
    }))
}

#[test]
fn a_cart_gets_through_a_crowd() {
    let Some(vanilla) = cart_through_a_crowd(Tweaks::default()) else { return };
    let way = cart_through_a_crowd(Tweaks { make_way: true, ..Tweaks::default() }).unwrap();
    eprintln!("through the crowd: original {vanilla:?} ticks, making way {way:?}");
    assert!(way.is_some_and(|t| vanilla.is_none_or(|v| t <= v)));
}
