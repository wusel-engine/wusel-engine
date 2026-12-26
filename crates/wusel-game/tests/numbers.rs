//! The changeable numbers (numbers.rs). The tests need an installation
//! (`WUSEL_DATA`) and skip without one.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};
use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Id, Kind, PileRole};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::numbers::{Numbers, stats};
use wusel_game::randmap;
use wusel_game::rules::Rules;
use wusel_stats::{Changes, Stat, Subject};

pub(crate) fn rules() -> Option<Arc<Rules>> {
    static R: OnceLock<Option<Arc<Rules>>> = OnceLock::new();
    R.get_or_init(|| {
        let dir = install::find();
        if dir.is_none() {
            eprintln!("skipped: no installation (WUSEL_DATA)");
        }
        Some(Arc::new(Rules::load(&dir?, false).unwrap()))
    })
    .clone()
}

pub(crate) fn changed(rules: &Rules, list: &[(&str, i32)]) -> Arc<Rules> {
    let known = stats(rules);
    for (key, v) in list {
        let name = key.split_once('/').map_or(*key, |k| k.1);
        let s = known.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no number {name}"));
        assert!((s.min..=s.max).contains(v), "{key} = {v} is outside {}..={}", s.min, s.max);
    }
    Arc::new(rules.with_changes(&Changes(list.iter().map(|&(k, v)| (k.into(), v)).collect())))
}

/// `numbers.txt` has every name there ever was, with the tribes it is for. It
/// only grows: presets that people keep name them. `WUSEL_WRITE_NUMBERS=1` adds the
/// new ones.
#[test]
fn names_are_for_ever() {
    let Some(rules) = rules() else { return };
    let mut now: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let list = stats(&rules);
    for s in &list {
        let new = now.entry(s.name.clone()).or_default().insert(s.tribe.map_or("-".into(), |t| t.to_string()));
        assert!(new, "{} is there twice", s.name);
        assert!(s.min <= s.original && s.original <= s.max && s.min < s.max, "{s:?}");
        assert!(s.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.'), "{}", s.name);
        assert!(s.name == s.field || s.name.ends_with(&format!(".{}", s.field)), "{s:?}");
        assert_eq!(s.of.is_empty(), s.subject == Subject::General, "{s:?}");
    }
    for (name, tribes) in &now {
        assert!(tribes.len() == 1 || !tribes.contains("-"), "{name}: for all and for single tribes");
    }
    // network games have other values, but the same names
    let network = Rules::load(&rules.game_dir, true).unwrap();
    let names = |list: &[Stat]| list.iter().map(|s| (s.name.clone(), s.tribe)).collect::<Vec<_>>();
    assert_eq!(names(&stats(&network)), names(&list));
    // one name, one kind of number
    let mut units = BTreeMap::new();
    for s in &list {
        let unit = format!("{:?}", s.unit);
        assert_eq!(units.entry(s.name.clone()).or_insert_with(|| unit.clone()), &unit, "{}", s.name);
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/numbers.txt");
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut stored: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for line in text.lines() {
        let mut words = line.split(' ').map(str::to_owned);
        stored.insert(words.next().unwrap(), words.collect());
    }
    for (name, tribes) in &stored {
        let here = now.get(name).or_else(|| list.iter().find(|s| s.old.contains(&name.as_str())).and_then(|s| now.get(&s.name)));
        assert!(here.is_some_and(|h| h.is_superset(tribes)), "{name} is gone (tribes {tribes:?}); if it has a new name, list the old one in `Stat::old`");
    }
    if std::env::var_os("WUSEL_WRITE_NUMBERS").is_some() {
        for (name, tribes) in now {
            stored.entry(name).or_default().extend(tribes);
        }
        let text: String = stored.iter().map(|(n, t)| format!("{n} {}\n", t.iter().cloned().collect::<Vec<_>>().join(" "))).collect();
        std::fs::write(path, text).unwrap();
        return;
    }
    for (name, tribes) in &now {
        assert!(stored.get(name).is_some_and(|t| t.is_superset(tribes)), "{name} is not in numbers.txt (run with WUSEL_WRITE_NUMBERS=1)");
    }
}

#[test]
fn no_change_changes_nothing() {
    let Some(rules) = rules() else { return };
    assert_eq!(rules.numbers, Numbers::original());
    // written out, unknown, or changed there and back
    let list = stats(&rules);
    let mut c = Changes::default();
    c.0.insert("moon.cost.cheese".into(), 3);
    for s in &list {
        c.0.insert(format!("{}/{}", s.tribe.unwrap_or(9), s.name), s.original);
    }
    let same = rules.with_changes(&c);
    assert_eq!(same.hash, rules.hash);
    assert_eq!(same.numbers, rules.numbers);
    assert_eq!(same.changes, c, "a preset passes through unharmed");

    let other = changed(&rules, &[("woodcutter.cost.boards", 9)]);
    assert_ne!(other.hash, rules.hash);
    // the list and the next changes start from the original numbers
    assert_eq!(stats(&other), list);
    assert_eq!(other.with_changes(&Changes::default()).hash, rules.hash);
    let again = other.with_changes(&other.changes);
    assert_eq!(again.hash, other.hash);
    // one for all tribes is the same as one for each
    let tribes: Vec<String> = (0..9).filter(|&t| t != 3).map(|t| format!("{t}/woodcutter.cost.boards")).collect();
    let each = changed(&rules, &tribes.iter().map(|t| (t.as_str(), 9)).collect::<Vec<_>>());
    assert_eq!(each.hash, other.hash);
    assert_ne!(changed(&rules, &[("0/woodcutter.cost.boards", 9)]).hash, other.hash);
}

/// Set every number alone and read it back from the changed rules' own list:
/// what is applied is what was asked, up to the steps the game counts in.
#[test]
fn every_number_arrives() {
    let Some(rules) = rules() else { return };
    let list = stats(&rules);
    let mut wrong = Vec::new();
    for want in [|s: &Stat| s.min, |s: &Stat| s.max] {
        // all at once, so that this takes no time
        let mut c = Changes::default();
        for s in &list {
            c.set(s, want(s));
        }
        let mut r = rules.with_changes(&c);
        r.forget_original();
        for (s, now) in list.iter().zip(stats(&r)) {
            assert_eq!((&s.name, s.tribe), (&now.name, now.tribe));
            let off = (now.original - want(s)).abs();
            // health of towers and ticks are rounded; a range follows its lower end
            let step = match s.unit {
                wusel_stats::Unit::Milliseconds => 7000,
                wusel_stats::Unit::Percent => 1,
                _ => 0,
            };
            let follows = s.field.starts_with("range") || s.field == "sight";
            if off > step && !follows {
                wrong.push(format!("{:?}/{}: {} instead of {}", s.tribe, s.name, now.original, want(s)));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

pub(crate) fn island(rules: Arc<Rules>, tribes: &[u8], seed: u32) -> Game {
    let p = randmap::Params { seed, size: 256, land: 60, players: tribes.len() as u32, ..Default::default() };
    let map = MapFile::parse(randmap::generate(&p)).unwrap();
    let mut g = Game::from_map_with_tribes(&map, rules, tribes).unwrap();
    for (i, p) in g.mil.players.iter_mut().enumerate() {
        p.alliance = i as u8 + 1;
    }
    g
}

pub(crate) fn near(g: &Game, at: Pos, r: usize, ok: impl Fn(&Game, Pos) -> bool) -> Option<Pos> {
    Spiral::get().up_to(r).iter().map(|e| at.offset(e.dx as i32, e.dy as i32)).find(|&c| g.world.inside(c) && ok(g, c))
}

pub(crate) fn spawn(g: &mut Game, player: u8, stype: u16, at: Pos) -> Option<Id> {
    let c = near(g, at, 30, |g, c| g.world.free(c))?;
    g.spawn_settler(player, stype, c)
}

pub(crate) fn house(g: &mut Game, player: u8, btype: u16) -> Option<Id> {
    let at = near(g, g.players[player as usize - 1].start, 34, |g, c| g.check_build(player, btype, c).is_some())?;
    g.place_finished_building(player, btype, at)
}

fn soldiers(tribe: u8) -> Vec<u16> {
    match tribe {
        0 => (29..=37).chain([44, 45]).collect(),
        1 => (29..=34).chain(38..=40).chain([44, 45]).collect(),
        2 => (29..=34).chain(41..=45).collect(),
        3 => vec![29, 32, 54],
        _ => (29..=34).chain([44, 45]).chain(61..=63).collect(),
    }
}

/// Everything that has a number happens at once: computer players, one of every
/// building, every soldier in one battle, all spells, vehicles, specialists.
fn turmoil(rules: Arc<Rules>, tribes: &[u8], ticks: u32) -> Game {
    let mut g = island(rules.clone(), tribes, 7);
    let n = tribes.len() as u8;
    let middle = Pos::new(g.world.w / 2, g.world.h / 2);
    let mut orders = Vec::new();
    for p in 1..=n {
        let start = g.players[p as usize - 1].start;
        let tribe = tribes[p as usize - 1];
        for t in soldiers(tribe) {
            for _ in 0..2 {
                spawn(&mut g, p, t, middle.offset(8 * p as i32 - 12, 0));
            }
        }
        for t in if tribe == 3 { vec![52, 53, 55] } else { vec![46, 47, 48, 49, 50, 2, 3, 60] } {
            spawn(&mut g, p, t, start);
        }
        for t in 1..=5 {
            for at in [start, middle] {
                g.add_vehicle(p, t, at, -1);
            }
        }
        g.players[p as usize - 1].mana += 500;
        for good in [7u8, 32, 14, 20, 34, 8, 3, 9, 11, 24, 10, 16, 36, 22, 2, 17, 40, 31, 18] {
            g.drop_goods(start, good, 24);
        }
        let mut types: Vec<i32> = rules.data.buildings[tribe as usize].keys().copied().filter(|t| !(53..=57).contains(t) && !(59..=79).contains(t)).collect();
        types.sort();
        for t in types {
            let Some(id) = house(&mut g, p, t as u16) else { continue };
            match t {
                24 => orders.extend((0..10).map(|slot| (p, Command::RecruitOrder { id, slot, delta: 5 }))),
                23 | 58 => orders.extend((1..=5).map(|vtype| (p, Command::WorkshopOrder { id, vtype, delta: 3 }))),
                _ => {}
            }
        }
        // and one of each to build
        for t in [1u16, 3, 40, 46] {
            if let Some(at) = near(&g, start, 30, |g, c| g.check_build(p, t, c).is_some()) {
                orders.push((p, Command::Build { player: p, btype: t, at }));
            }
        }
    }
    g.step(&orders);
    for p in 1..=n {
        g.set_ai(p, 2);
    }
    for t in 0..ticks {
        let mut orders = Vec::new();
        let p = (t / 25 % n as u32) as u8 + 1;
        let start = g.players[p as usize - 1].start;
        if t % 25 == 0 {
            let spell = (t / 25 / n as u32 % 8) as u8;
            let at = if t % 50 == 0 { middle } else { start };
            g.cast_spell_free(p, spell, at);
        }
        if t % 200 == 0 {
            let own = |kind: &dyn Fn(&Kind) -> bool| -> Vec<Id> {
                g.entities.iter().filter(|e| e.alive && e.owner == p && kind(&e.kind)).map(|e| e.id).collect()
            };
            let fighters = own(&|k| matches!(k, Kind::Settler(s) if wusel_game::military::is_unit(s.stype)));
            orders.push((p, Command::MoveUnits { player: p, ids: fighters, to: middle, flags: 0 }));
            let people = own(&|k| matches!(k, Kind::Settler(s) if wusel_game::specialists::is_specialist(s.stype)));
            orders.push((p, Command::MoveSpecialists { player: p, ids: people, to: middle.offset(t as i32 % 30, 9) }));
            let priest = own(&|k| matches!(k, Kind::Settler(s) if s.stype == 45));
            if let Some(&priest) = priest.first() {
                orders.push((p, Command::CastSpell { priest, spell: (t / 200 % 8) as u8, at: middle }));
            }
            let wheels = own(&|k| matches!(k, Kind::Vehicle(_)));
            for &id in &wheels {
                orders.push((p, Command::RequestAmmo { id }));
                if g.entities.vehicle(id).is_some_and(|v| v.vtype == 5) {
                    orders.push((p, Command::MorphFoundationCart { id }));
                }
            }
            orders.push((p, Command::MoveVehicles { player: p, ids: wheels, to: middle }));
        }
        g.step(&orders);
    }
    g
}

/// Both ends of every limit are playable, together and mixed: the numbers in
/// changing groups at their least and at their most.
#[test]
fn both_ends_are_playable() {
    let Some(rules) = rules() else { return };
    let list = stats(&rules);
    let ticks: u32 = std::env::var("WUSEL_TICKS").ok().and_then(|t| t.parse().ok()).unwrap_or(2000);
    // bit k of a number's place in the list decides in round k: every number is
    // least and most, next to others that are the same or the opposite
    let mut rounds: Vec<(String, Changes)> = Vec::new();
    for (name, pick) in [("least", 0usize), ("most", usize::MAX)] {
        rounds.push((name.into(), choose(&list, |_| pick & 1 == 1)));
    }
    for k in 0..3 {
        for flip in [0, 1] {
            rounds.push((format!("bit {k}, {flip}"), choose(&list, |i| (i >> k) & 1 != flip)));
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        let work = || {
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((name, c)) = rounds.get(i) else { return };
                let r = Arc::new(rules.with_changes(c));
                for tribes in [[0, 1, 3], [2, 4, 0]] {
                    let g = turmoil(r.clone(), &tribes, ticks);
                    let alive = g.entities.iter().filter(|e| e.alive).count();
                    println!("{name}, tribes {tribes:?}: {alive} entities, hash {:x}", g.state_hash());
                }
            }
        };
        let threads: Vec<_> = (0..4).map(|_| sc.spawn(work)).collect();
        for t in threads {
            t.join().expect("a limit is not playable");
        }
    });
}

fn choose(list: &[Stat], most: impl Fn(usize) -> bool) -> Changes {
    let mut c = Changes::default();
    for (i, s) in list.iter().enumerate() {
        c.set(s, if most(i) { s.max } else { s.min });
    }
    c
}

pub(crate) fn site(g: &Game, id: Id) -> &wusel_game::entity::Site {
    g.entities.building(id).unwrap().site.as_ref().unwrap()
}

/// Ticks a settler needs for a straight walk.
fn walk(g: &mut Game, id: Id, to: Pos) -> u32 {
    let from = g.tick;
    for _ in 0..4000 {
        g.step(&[]);
        if g.entities.get(id).unwrap().pos == to {
            break;
        }
    }
    g.tick - from
}

#[test]
fn buildings_and_goods() {
    let Some(rules) = rules() else { return };
    let r = changed(&rules, &[
        ("woodcutter.cost.boards", 7),
        ("0/woodcutter.cost.stone", 0),
        ("woodcutter.output", 3),
        ("smallresidence.residents", 17),
        ("bigtower.garrison.swordsmen", 5),
        ("bigtower.garrison.bowmen", 1),
        ("bigtower.health", 40),
        ("pile.limit", 20),
        ("bigtemple.priests", 1),
        ("bigtemple.mana", 77),
        ("shipyard.cost.gold", 4),
        ("forester.radius", 5),
    ]);
    // all directions of a shipyard, all tribes
    for tribe in [0, 1, 2, 4] {
        for t in (58..=63).chain([76, 77]) {
            assert_eq!(r.data.buildings[tribe][&t].gold, 4);
        }
    }
    // Each in a game of its own, on some island that has room for it. Returns
    // beds and mana from before, too.
    let with = |btype: u16| {
        let found = (1..30).find_map(|seed| {
            let mut g = island(r.clone(), &[0, 1], seed);
            let (beds, mana) = (g.players[0].beds, g.players[0].mana);
            house(&mut g, 1, btype).map(|id| (g, id, beds, mana))
        });
        found.unwrap_or_else(|| panic!("no room for building {btype}"))
    };
    let (mut g, tower, ..) = with(47);
    g.ensure_tower(tower);
    let t = &g.mil.towers[&tower];
    assert_eq!((t.top.iter().filter(|&&t| !t).count(), t.top.iter().filter(|&&t| t).count(), t.max_hp), (5, 1, 40));
    let (g, temple, _, mana) = with(44);
    assert_eq!((g.entities.building(temple).unwrap().to_release, g.players[0].mana - mana), (1, 77));
    let (mut g, home, beds, _) = with(40);
    assert_eq!((g.entities.building(home).unwrap().to_release, g.players[0].beds - beds), (17, 17));
    let start = g.players[0].start;
    let at = near(&g, start, 30, |g, c| g.check_build(1, 1, c).is_some()).unwrap();
    g.step(&[(1, Command::Build { player: 1, btype: 1, at })]);
    let id = g.world.map_obj[g.world.idx(at)];
    assert_eq!(site(&g, id).cost, [7, 0, 0]);

    // a pile takes 20
    let free = near(&g, Pos::new(g.world.w / 2, g.world.h / 2), 40, |g, c| g.world.free(c) && g.eco_of(c) != 0).unwrap_or(start);
    g.drop_goods(free, 22, 40);
    let most = g.entities.iter().filter_map(|e| if let Kind::Pile(p) = &e.kind { (p.good == 22 && p.role == PileRole::Anywhere).then_some(p.amount) } else { None }).max();
    assert_eq!(most, Some(20));

    // the woodcutter's logs come in threes
    let trees = g.players[0].produced[22];
    house(&mut g, 1, 1).unwrap();
    for _ in 0..6000 {
        g.step(&[]);
        if g.players[0].produced[22] > trees {
            break;
        }
    }
    assert_eq!(g.players[0].produced[22] - trees, 3);
}

#[test]
fn land_of_a_tower() {
    let Some(rules) = rules() else { return };
    let land = |r: Arc<Rules>| {
        let mut g = island(r, &[0, 1], 7);
        let at = g.players[0].start;
        let mut far = 0;
        g.step(&[]);
        for i in 0..g.world.cells() {
            if g.world.owner[i] == 1 {
                far = far.max(g.world.pos(i).dist(at));
            }
        }
        (g.world.owner.iter().filter(|&&o| o == 1).count(), far)
    };
    let original = land(rules.clone());
    let small = land(changed(&rules, &[("smalltower.territory", 12), ("bigtower.territory", 12), ("castle.territory", 12)]));
    let big = land(changed(&rules, &[("smalltower.territory", 45), ("bigtower.territory", 45), ("castle.territory", 45)]));
    assert!(small.0 < original.0 / 4 && original.0 < big.0, "{small:?} {original:?} {big:?}");
}

#[test]
fn units() {
    let Some(rules) = rules() else { return };
    let r = changed(&rules, &[
        ("0/swordsman1.health", 444),
        ("swordsman1.damage", 33),
        ("digger.step", 5 * 71),
        ("bowman2.range.max", 6),
        ("bowman2.range.min", 7),
        ("swordsman3.cost.gold", 1),
        ("squadleader.cost.armor", 2),
        ("1/warmachine.health", 50),
        ("cart.step", 20 * 71),
    ]);
    let g = island(r.clone(), &[0, 1], 7);
    assert_eq!((g.max_hp(0, 29), g.max_hp(1, 29), g.base_damage(0, 29), g.base_damage(1, 29)), (444, rules.data.settlers[1][&29].health, 33, 33));
    assert_eq!((r.numbers.step_ticks(2, false), r.numbers.step_ticks(3, false)), (5, 9));
    assert_eq!((r.numbers.step_ticks(29, true), r.numbers.step_ticks(29, false)), (7, 9));
    let reach = r.numbers.reach[33];
    assert_eq!((reach.first, reach.last, reach.sight), (7, 7, 15), "in order, whatever was asked");
    assert_eq!((r.numbers.recruit(31).gold, r.numbers.recruit(34).gold, r.numbers.recruit(44).armor), (1, 2, 2));
    assert_eq!((g.vehicle_max_hp(1, 4), g.vehicle_max_hp(0, 4)), (50, 125));
    assert_eq!(r.numbers.vehicle_step[5], 20);

    // a digger's walk
    let time = |rules: Arc<Rules>| {
        let mut g = island(rules, &[0, 1], 7);
        let from = g.players[0].start;
        let id = spawn(&mut g, 1, 2, from).unwrap();
        let from = g.entities.get(id).unwrap().pos;
        let sector = g.tiling().sector(&g.world, from);
        let to = near(&g, from.offset(20, 0), 8, |g, c| g.world.free(c) && g.tiling().sector(&g.world, c) == sector).unwrap();
        g.step(&[(1, Command::Move { id, to })]);
        walk(&mut g, id, to)
    };
    let (slow, fast) = (time(rules.clone()), time(changed(&rules, &[("digger.step", 3 * 71)])));
    assert!(fast * 2 < slow, "{fast} {slow}");
}

#[test]
fn spells_and_general_numbers() {
    let Some(rules) = rules() else { return };
    let r = changed(&rules, &[
        ("0/giftspell.mana", 3),
        ("1/giftspell.amount.min", 9),
        ("1/giftspell.amount.max", 9),
        ("0/attackspell.damage", 5),
        ("start.beds", 100),
        ("mushroomfarmer.cost.mana", 8),
    ]);
    let mut g = island(r.clone(), &[0, 1], 7);
    assert_eq!((g.spell_cost(1, 0), g.spell_cost(2, 0)), (3, 8));
    let old = island(rules.clone(), &[0, 1], 7);
    assert_eq!(g.players[0].beds - old.players[0].beds, 90);
    assert_eq!((g.dark_unit_cost(53), old.dark_unit_cost(53)), (8, 5));
    let count = |g: &Game| g.entities.iter().filter(|e| e.alive && matches!(&e.kind, Kind::Pile(p) if p.role == PileRole::Anywhere)).count();
    let before = count(&g);
    let at = g.players[1].start;
    g.cast_spell_free(2, 0, at);
    assert_eq!(count(&g) - before, 9);
}

/// A changed game goes on the same from a save as without a break.
#[test]
fn a_changed_game_is_saved() {
    let Some(rules) = rules() else { return };
    let r = Arc::new(rules.with_changes(&choose(&stats(&rules), |i| i % 3 == 0)));
    let mut a = turmoil(r.clone(), &[0, 4, 3], 600);
    let mut b: Game = bincode::deserialize(&bincode::serialize(&a).unwrap()).unwrap();
    b.rebuild_derived(r);
    for _ in 0..600 {
        a.step(&[]);
        b.step(&[]);
    }
    assert_eq!(a.state_hash(), b.state_hash());
}
