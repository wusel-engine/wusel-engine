//! The numbers players of The Settlers IV have worked out over the years, held against what our
//! rules do in a running match: how long a workshop takes, how many blows somebody stands, how
//! strong a player is. Every test prints its table (`--nocapture`): what players' lists say, what
//! we do. Where the lists are wrong (measured in the original game) both numbers stand here.
use std::sync::{Arc, OnceLock};
use wusel_formats::install;
use wusel_game::entity::{Id, PileRole};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::military::{bt, fight_part};
use wusel_game::production;
use wusel_game::randmap::{Params, map_for_path, name_of};
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};

const TRIBES: [(u8, &str); 4] = [(0, "Romans"), (1, "Vikings"), (2, "Mayas"), (4, "Trojans")];
const CARRIER: u16 = 1;
const SWORD: u16 = 29;
const GEOLOGIST: u16 = 49;
const BOW: u16 = 32;

/// None: the game is not here.
fn rules() -> Option<Arc<Rules>> {
    static R: OnceLock<Option<Arc<Rules>>> = OnceLock::new();
    R.get_or_init(|| Some(Arc::new(Rules::load(&install::find()?, false).expect("the game's files")))).clone()
}

/// A match of people on a random map.
fn match_of(tribes: &[u8]) -> Option<Game> {
    let players = tribes.len().max(2);
    let p = Params { seed: 7, size: 256.max(64 * players as u32), players: players as u32, ..Params::default() };
    let map = map_for_path(std::path::Path::new(&name_of(&p))).expect("a random map");
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = 3;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < tribes.len() { Slot { team: n as u8 + 1, kind: 1 } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = tribes.to_vec();
    setup.tribes.resize(setup.slots.len(), 0);
    Some(Game::from_map_with(&map, rules()?, setup).expect("a match"))
}

/// One line of a table; false if ours is not `right`.
fn row(what: &str, lists: &str, ours: &str, right: &str) -> bool {
    let word = if ours != right {
        "**DIFFERS**"
    } else if lists == right {
        "same"
    } else {
        "the lists are wrong"
    };
    println!("| {what} | {lists} | {ours} | {word} |");
    ours == right
}

/// Pioneers have been all around the start of player 1.
fn more_land(g: &mut Game) {
    let start = g.players[0].start;
    for e in Spiral::get().up_to(70) {
        let c = start.offset(e.dx as i32, e.dy as i32);
        if g.world.inside(c) && g.world.owner_at(c) == 0 {
            g.pioneer_claim(1, c);
        }
    }
}

/// A finished building of player 1 near his start, with its worker, everything he needs and his
/// tool.
fn with_building(g: &mut Game, name: &str) -> Id {
    let names = g.rules().names().clone();
    let t = names.g(&format!("BUILDING_{name}")) as u16;
    let tribe = g.tribe_of(1);
    let start = g.players[0].start;
    let near = || Spiral::get().up_to(70).iter().map(|e| start.offset(e.dx as i32, e.dy as i32));
    // (a mine works anywhere if the ore is there)
    let like = if name.ends_with("MINE") { names.g("BUILDING_SAWMILL") as u16 } else { t };
    let mut at = near().find(|&p| g.check_build(1, like, p).is_some());
    if at.is_none() {
        more_land(g);
        at = near().find(|&p| g.check_build(1, like, p).is_some());
    }
    let at = at.unwrap_or_else(|| panic!("no place for {name}"));
    let id = g.place_finished_building(1, t, at).expect("a building");
    let info = g.building_info(tribe, t).expect("a building of this tribe");
    let door = at.offset(info.door.0, info.door.1);
    for _ in 0..4 {
        let c = g.free_cell_near(door).expect("room for a carrier");
        g.spawn_settler(1, CARRIER, c);
    }
    if info.tool > 0 {
        let around = Spiral::get().up_to(12).iter().map(|e| door.offset(e.dx as i32, e.dy as i32));
        let free = |c: &Pos| g.world.free(*c) && g.world.pile[g.world.idx(*c)] == 0 && g.world.deco[g.world.idx(*c)] == 0;
        let c = around.skip(20).find(free).expect("room for a tool");
        g.create_pile(c, info.tool as u8, 2, PileRole::Storage, 0);
    }
    id
}

/// Every pile of the building of one kind is set to `n`; the smallest there was.
fn set_piles(g: &mut Game, id: Id, role: PileRole, n: u8) -> u8 {
    let piles = g.entities.building(id).expect("the building").piles.clone();
    let mut least = u8::MAX;
    for p in piles {
        if let Some(p) = g.entities.pile_mut(p).filter(|p| p.role == role) {
            least = least.min(p.amount);
            p.amount = n;
        }
    }
    least
}

/// Ticks from one unit to the next, nothing ever missing: what goes in is counted, so it does
/// not matter where the product goes.
fn cycle(base: &Game, name: &str) -> u32 {
    let mut g = base.clone();
    let id = with_building(&mut g, name);
    for n in &mut g.players[0].tool_orders {
        *n = 100;
    }
    let mut taken = Vec::new();
    for _ in 0..14_000 {
        g.step(&[]);
        set_piles(&mut g, id, PileRole::Production, 0);
        if set_piles(&mut g, id, PileRole::Deliver, 8) < 8 {
            taken.push(g.tick);
        }
        if taken.len() > 28 {
            break;
        }
    }
    assert!(taken.len() > 12, "{name} works: {taken:?}");
    // several goods are taken one after the other: the time after which it repeats (at the start
    // the first of them are there sooner)
    let steady = |k: usize| {
        let d: Vec<u32> = taken[4..].windows(k + 1).map(|w| w[k] - w[0]).collect();
        let least = *d.iter().min().expect("some");
        let share = d.iter().filter(|&&x| x == least).count() * 100 / d.len();
        // (a ranch that has an animal ready looks after it first, three times out of four)
        (share >= 80 || name == "ANIMALRANCH" && k == 2).then_some(least)
    };
    (1..=4).find_map(steady).unwrap_or_else(|| panic!("{name}: no steady work: {taken:?}"))
}

/// The same as the rules calculate it.
fn told(g: &Game, tribe: u8, name: &str) -> Option<u32> {
    let house = g.rules().names().g(&format!("BUILDING_{name}")) as u16;
    production::round_ticks(g.rules().as_ref(), tribe, house)
}

/// Ticks per unit by tribe (0: the tribe has none): what players' lists say, what is right.
const WORKSHOPS: &[(&str, [u32; 4], [u32; 4])] = &[
    ("SAWMILL", [271, 274, 252, 284], [271, 274, 252, 284]),
    ("MILL", [187, 224, 237, 224], [187, 224, 237, 244]),
    ("BAKERY", [489, 412, 396, 435], [489, 412, 396, 435]),
    ("SLAUGHTERHOUSE", [178, 217, 207, 170], [178, 217, 207, 170]),
    ("SMELTGOLD", [301, 279, 319, 426], [301, 279, 319, 426]),
    ("SMELTIRON", [283, 272, 373, 362], [283, 272, 373, 362]),
    ("WEAPONSMITH", [390, 326, 422, 402], [390, 326, 422, 402]),
    ("TOOLSMITH", [308, 291, 377, 347], [308, 291, 377, 347]),
    ("AMMOMAKERHUT", [127, 0, 272, 426], [127, 0, 272, 326]),
    // (the lists have 23.25 more: the wait of 31 ticks after three feedings out of four)
    ("ANIMALRANCH", [398, 326, 233, 301], [398, 326, 233, 301]),
    ("DONKEYRANCH", [270, 323, 427, 364], [270, 323, 427, 364]),
    ("SMALLTEMPLE", [430, 389, 187, 204], [430, 389, 187, 204]),
    ("MEADMAKERHUT", [0, 371, 0, 0], [0, 371, 0, 0]),
    ("TEQUILAMAKERHUT", [0, 0, 316, 0], [0, 0, 316, 0]),
    ("SUNFLOWEROILMAKERHUT", [0, 0, 0, 237], [0, 0, 0, 237]),
];

fn workshops(of: usize) {
    let (tribe, name) = TRIBES[of];
    let Some(base) = match_of(&[tribe, 0]) else { return };
    let mut good = true;
    for (house, lists, right) in WORKSHOPS {
        if right[of] > 0 {
            let ours = cycle(&base, house);
            // (what the help pages say without playing)
            assert_eq!(told(&base, tribe, house), Some(ours), "{name}, {house}: the rules know it");
            good &= row(&format!("ticks per unit, {name}, {}", house.to_lowercase()), &lists[of].to_string(), &ours.to_string(), &right[of].to_string());
        }
    }
    assert!(good, "see the table");
}

#[test]
fn workshops_of_the_romans() {
    workshops(0);
}

#[test]
fn workshops_of_the_vikings() {
    workshops(1);
}

#[test]
fn workshops_of_the_mayas() {
    workshops(2);
}

#[test]
fn workshops_of_the_trojans() {
    workshops(3);
}

/// How a mine does whose 64 fields all have `fill` units: attempts, how many of them brought
/// something, ticks from success to success and from failure to failure without the other between.
fn mine(base: &Game, name: &str, fill: u8, ticks: u32) -> (u32, u32, Option<u32>, Option<u32>) {
    let mut g = base.clone();
    let id = with_building(&mut g, name);
    let at = g.entities.get(id).expect("the mine").pos;
    let kind = production::mine_kind(g.entities.building(id).expect("a mine").btype).expect("a mine").0;
    let mut tries: Vec<(u32, bool)> = Vec::new();
    let mut chance = u64::from(fill) + 1;
    for _ in 0..ticks {
        for e in &Spiral::get().entries[..64] {
            let c = at.offset(e.dx as i32, e.dy as i32);
            if g.world.inside(c) {
                let i = g.world.idx(c);
                g.world.resource[i] = if fill > 0 { kind << 4 | fill } else { 0 };
            }
        }
        g.entities.building_mut(id).expect("the mine").credits = 100;
        // (in a match others draw numbers in between; here nobody does, and always as many
        // numbers from one attempt to the next are no longer chance)
        chance = chance.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(1);
        for _ in 0..chance >> 61 {
            g.rng.next();
        }
        g.step(&[]);
        set_piles(&mut g, id, PileRole::Production, 0);
        let b = g.entities.building(id).expect("the mine");
        if b.credits < 100 {
            tries.push((g.tick, b.history & 1 == 1));
        }
    }
    let between = |ok: bool| tries.windows(2).filter(|w| w[0].1 == ok).map(|w| w[1].0 - w[0].0).min();
    (tries.len() as u32, tries.iter().filter(|t| t.1).count() as u32, between(true), between(false))
}

#[test]
fn mines() {
    // ticks for an attempt that brings something
    let known: &[(&str, [u32; 4])] = &[
        ("COALMINE", [123, 123, 137, 157]),
        ("IRONMINE", [123, 141, 153, 155]),
        ("GOLDMINE", [123, 123, 153, 164]),
        ("SULFURMINE", [123, 123, 155, 155]),
        ("STONEMINE", [123, 143, 155, 173]),
    ];
    let mut good = true;
    for (of, (tribe, who)) in TRIBES.into_iter().enumerate() {
        let Some(base) = match_of(&[tribe, 0]) else { return };
        for (name, ticks) in known {
            let (_, _, success, _) = mine(&base, name, 15, 1500);
            assert_eq!(told(&base, tribe, name), success, "{who}, {name}: the rules know it");
            let ours = success.expect("a full mine finds something").to_string();
            let lists = ticks[of].to_string();
            good &= row(&format!("ticks per find, {who}, {}", name.to_lowercase()), &lists, &ours, &lists);
        }
        if of == 0 {
            let (_, none, _, failure) = mine(&base, "COALMINE", 0, 1500);
            assert_eq!(none, 0);
            good &= row("ticks per attempt that finds nothing", "99", &failure.expect("attempts").to_string(), "99");
            for (fill, chance) in [(1, 25), (2, 50), (3, 75), (4, 100), (15, 100)] {
                let (tries, found, ..) = mine(&base, "COALMINE", fill, 40_000);
                let ours = found * 100 / tries.max(1);
                // (some 350 attempts: three times the usual spread)
                let near = ours.abs_diff(chance) <= 8;
                good &= row(&format!("chance of a field with {fill} left (measured {ours} %)"), &format!("{chance} %"), &format!("{} %", if near { chance } else { ours }), &format!("{chance} %"));
            }
        }
    }
    assert!(good, "see the table");
}

/// Hits the attacker lands on somebody who does not fight back: the damage and the ticks between
/// two hits.
fn hits(tribe: u8, stype: u16, far: i32) -> Option<(i32, u32)> {
    let mut g = match_of(&[tribe, 0])?;
    let start = g.players[0].start;
    let open = |p: Pos| {
        let cells = Spiral::get().up_to(12);
        let ok = |s: &&wusel_game::grid::SpiralEntry| {
            let c = p.offset(s.dx as i32, s.dy as i32);
            g.world.inside(c) && g.world.free(c) && g.world.owner_at(c) == 0
        };
        cells.iter().filter(ok).count()
    };
    let (w, h) = (g.world.w as i32, g.world.h as i32);
    let all = (24..h - 24).step_by(8).flat_map(|y| (24..w - 24).step_by(8).map(move |x| Pos::new(x, y)));
    let at = all.max_by_key(|&p| (open(p), -p.dist(start))).expect("an open field");
    let me = g.free_cell_near(at)?;
    let me = g.spawn_settler(1, stype, me)?;
    g.make_unit(me);
    let foe = g.free_cell_near(at.offset(far, 0))?;
    // (somebody without weapons steps aside between two blows: a soldier who cannot move does not)
    let foe = g.spawn_settler(2, SWORD, foe)?;
    g.make_unit(foe);
    g.mil.units.get_mut(&foe)?.frozen_until = u32::MAX;
    let mut last = 100_000;
    g.entities.get_mut(foe)?.health = last;
    // (full strength, wherever they stand)
    g.mil.players[0].strength_override = 100;
    g.recompute_strength();
    let (mut damage, mut when) = (0, Vec::new());
    for _ in 0..600 {
        g.step(&[]);
        let now = g.entities.get(foe)?.health;
        if now < last {
            damage = last - now;
            when.push(g.tick);
            last = now;
        }
    }
    Some((damage, when.windows(2).map(|w| w[1] - w[0]).min()?))
}

#[test]
fn soldiers() {
    let Some(r) = rules() else { return };
    let mut good = true;
    // damage and ticks per attack: tribe, type, from how far, the lists, what is right
    let known: &[(&str, u8, u16, i32, (i32, u32), (i32, u32))] = &[
        ("swordsman L1", 0, SWORD, 1, (10, 13), (10, 13)),
        ("swordsman L1, Vikings", 1, SWORD, 1, (10, 14), (10, 14)),
        ("swordsman L2", 0, SWORD + 1, 1, (14, 13), (14, 13)),
        ("swordsman L3", 0, SWORD + 2, 1, (20, 13), (20, 13)),
        ("bowman L1", 0, BOW, 8, (4, 20), (4, 20)),
        ("bowman L2", 0, BOW + 1, 8, (6, 20), (6, 20)),
        ("bowman L3", 0, BOW + 2, 8, (8, 20), (8, 20)),
        ("bowman L3, Mayas", 2, BOW + 2, 8, (8, 21), (8, 21)),
        ("medic L1", 0, 35, 1, (4, 28), (4, 25)),
        ("medic L3", 0, 37, 1, (6, 28), (6, 25)),
        ("axe warrior L1", 1, 38, 2, (24, 25), (24, 25)),
        ("axe warrior L3", 1, 40, 2, (32, 25), (32, 25)),
        ("blowgun L1", 2, 41, 5, (3, 23), (3, 25)),
        ("blowgun L3", 2, 43, 5, (5, 23), (5, 25)),
        ("backpack catapult L1", 4, 61, 6, (8, 30), (8, 31)),
        ("backpack catapult L3", 4, 63, 6, (13, 30), (13, 31)),
        ("squad leader", 0, 44, 1, (21, 13), (21, 13)),
    ];
    for &(what, tribe, stype, far, lists, right) in known {
        let ours = hits(tribe, stype, far).unwrap_or_else(|| panic!("{what} hits"));
        let word = |(d, t): (i32, u32)| format!("{d} every {t} ticks");
        good &= row(&format!("damage, {what}"), &word(lists), &word(ours), &word(right));
    }
    // health: the first level, the others follow
    let health: &[(&str, u8, u16, [i32; 3], [i32; 3])] = &[
        ("swordsmen", 0, SWORD, [100, 150, 210], [100, 150, 210]),
        ("bowmen", 0, BOW, [75, 120, 160], [75, 120, 160]),
        ("bowmen, Trojans alone", 4, BOW, [60, 105, 135], [60, 105, 135]),
        ("medics", 0, 35, [85, 120, 185], [75, 120, 185]),
        ("axe warriors", 1, 38, [75, 120, 175], [75, 120, 175]),
        ("blowguns", 2, 41, [85, 125, 190], [85, 125, 190]),
        ("backpack catapults", 4, 61, [30, 40, 45], [30, 40, 45]),
    ];
    let of = |tribe: u8, stype: u16| r.data.settlers[usize::from(tribe)].get(&i32::from(stype)).map_or(0, |s| s.health);
    for &(what, tribe, first, lists, right) in health {
        let ours = [0, 1, 2].map(|n| of(tribe, first + n));
        good &= row(&format!("health, {what}"), &format!("{lists:?}"), &format!("{ours:?}"), &format!("{right:?}"));
    }
    let single: &[(&str, u8, u16, i32)] = &[
        ("squad leader", 0, 44, 215),
        ("shaman", 3, 54, 200),
        ("priest", 0, 45, 80),
        ("thief", 0, 48, 20),
        ("saboteur", 0, 46, 25),
        ("pioneer", 0, 47, 25),
        ("geologist", 0, 49, 25),
        ("gardener", 0, 50, 25),
        ("dark gardener", 3, 52, 100),
        ("dark swordsman", 3, SWORD, 120),
        ("dark bowman", 3, BOW, 100),
    ];
    for &(what, tribe, stype, lists) in single {
        good &= row(&format!("health, {what}"), &lists.to_string(), &of(tribe, stype).to_string(), &lists.to_string());
    }
    if let Some(g) = match_of(&[0, 0]) {
        for (what, stype, lists, right) in [("dark swordsman", SWORD, "11", "12"), ("dark bowman", BOW, "19", "19")] {
            let ours = g.numbers().attack_ticks(stype, g.part_frames(3, fight_part(stype, false), 0).1);
            good &= row(&format!("ticks per attack, {what}"), lists, &ours.to_string(), right);
        }
        let reach = |s: u16| g.numbers().reach[usize::from(s)].last;
        for (what, stype, lists, right) in [("bowmen", BOW, 10, 13), ("axe warriors", 38, 2, 2), ("blowguns", 41, 5, 8), ("backpack catapults", 61, 7, 10)] {
            good &= row(&format!("reach in fields, {what}"), &lists.to_string(), &reach(stype).to_string(), &right.to_string());
        }
    }
    assert!(good, "see the table");
}

/// An axe warrior beside somebody whom one blow kills gets an order ten ticks before the end of
/// that blow. The answer: ticks from its end until he leaves his cell, and until the other falls
/// (none: he does not).
fn order_in_a_blow(forced: bool) -> Option<(Option<u32>, Option<u32>)> {
    let mut g = match_of(&[1, 0])?;
    let start = g.players[0].start;
    // (nobody else is about: far from the towers of both)
    let from = Pos::new(g.world.w as i32 / 2, g.world.h as i32 / 2);
    let near = Spiral::get().up_to(60).iter().map(|e| from.offset(e.dx as i32, e.dy as i32));
    let free = |g: &Game, c: Pos| g.world.inside(c) && g.world.free(c);
    let at = near.into_iter().find(|&c| (-1..=9).all(|n| free(&g, c.offset(n, 0))) && c.dist(start) > 40)?;
    let foe = g.spawn_settler(2, GEOLOGIST, at.offset(1, 0))?;
    let me = g.spawn_settler(1, 40, at)?;
    g.make_unit(me);
    g.mil.players[0].strength_override = 100;
    g.recompute_strength();
    while g.unit(me)?.attack_until <= g.tick {
        g.step(&[]);
        assert!(g.tick < 200, "he strikes");
    }
    let end = g.unit(me)?.attack_until;
    while g.tick + 10 < end {
        g.step(&[]);
    }
    let here = g.entities.get(me)?.pos;
    let go = Command::MoveUnits { player: 1, ids: vec![me], to: at.offset(9, 0), flags: if forced { 4 } else { 0 } };
    g.step(&[(1, go)]);
    let (mut gone, mut fell) = (None, None);
    while g.tick < end + 60 {
        if gone.is_none() && g.entities.get(me)?.pos != here {
            gone = Some(g.tick - end);
        }
        if fell.is_none() && g.entities.get(foe).is_none_or(|e| !e.alive || e.health <= 0) {
            fell = Some(g.tick - end);
        }
        g.step(&[]);
    }
    Some((gone, fell))
}

#[test]
fn orders_in_the_middle_of_a_blow() {
    if rules().is_none() {
        return;
    }
    let word = |(gone, fell): (Option<u32>, Option<u32>)| {
        let fell = fell.map_or("the enemy lives".into(), |t| format!("the enemy falls {t} ticks later"));
        format!("goes {} ticks after its end, {fell}", gone.map_or("no".into(), |t| t.to_string()))
    };
    // (players say that Alt breaks it off. It does not in the original either; but without Alt he
    // strikes once more before he goes)
    let alt = word(order_in_a_blow(true).expect("a place"));
    let plain = order_in_a_blow(false).expect("a place");
    let mut good = row("axe warrior, order with Alt in the middle of a blow", "goes at once, no damage", &alt, "goes 0 ticks after its end, the enemy lives");
    good &= row("the same without Alt", "goes at the end of the blow, no damage", &word(plain), "goes 25 ticks after its end, the enemy falls 25 ticks later");
    assert!(good, "see the table");
}

#[test]
fn blows_until_somebody_falls() {
    let Some(mut g) = match_of(&[0, 0]) else { return };
    let start = g.players[0].start;
    let unit = |g: &mut Game, stype: u16| {
        let c = g.free_cell_near(start).expect("room");
        let id = g.spawn_settler(1, stype, c).expect("a soldier");
        g.make_unit(id);
        id
    };
    let (sword, bow) = (unit(&mut g, SWORD + 2), unit(&mut g, BOW + 2));
    // the fighting strength in percent from which on fewer blows do, and how many
    type Steps = &'static [(i32, i32)];
    let known: [(&str, Id, i32, Steps); 3] = [
        ("swordsman L3 against swordsman L3", sword, 210, &[(25, 42), (28, 35), (33, 30), (38, 27), (43, 24), (48, 21), (53, 20), (58, 18), (63, 17), (68, 15), (73, 14), (83, 13), (88, 12), (98, 11), (103, 10), (118, 9), (133, 8), (148, 7)]),
        ("swordsman L3 against bowman L3", sword, 160, &[(25, 32), (28, 27), (33, 23), (38, 20), (43, 18), (48, 16), (53, 15), (58, 14), (63, 13), (68, 12), (73, 11), (78, 10), (88, 9), (98, 8), (113, 7), (133, 6)]),
        ("bowman L3 against bowman L3", bow, 160, &[(25, 80), (32, 54), (44, 40), (57, 32), (69, 27), (81, 23), (94, 20), (106, 18), (119, 16), (131, 15), (144, 14)]),
    ];
    let mut good = true;
    for (what, who, health, steps) in known {
        let mut blows = |strength: i32| {
            g.mil.players[0].offence = strength;
            g.mil.players[0].defence = strength;
            let d = g.attack_damage(who);
            (health + d - 1) / d
        };
        // (strength is counted in 256ths and shown in percent)
        let mut ours: Vec<(i32, i32)> = Vec::new();
        for s in 64..=384 {
            let n = blows(s);
            if ours.last().is_none_or(|l| l.1 != n) {
                ours.push(((s * 100 + 128) / 256, n));
            }
        }
        let near = |a: &(i32, i32), b: &(i32, i32)| a.1 == b.1 && (a.0 - b.0).abs() <= 1;
        let same = ours.len() == steps.len() && ours.iter().zip(steps).all(|(a, b)| near(a, b));
        let list = |s: &[(i32, i32)]| s.iter().map(|(p, n)| format!("{p} %: {n}")).collect::<Vec<_>>().join(", ");
        good &= row(&format!("blows, {what}"), &list(steps), &if same { list(steps) } else { list(&ours) }, &list(steps));
    }
    assert!(good, "see the table");
}

/// The strength as players calculate it, in 256ths: a start by the number of players, 0.256 for
/// every stone and board and twice as much for a gold bar, three times all that for ornaments, 30
/// for a set of twelve, and less and less of it above 128, 256 and 320.
fn strength(players: usize, material: i64, ornaments: i64, sets: i64) -> (i64, i64) {
    let start = [153, 128, 109, 96, 85, 76, 69, 64][players - 1];
    let mut t = start + ((material + 2 * ornaments) * 256 + 127) / 1000 + 30 * sets;
    for step in [128, 256, 320] {
        if t > step {
            t = step + (t - step) / 2;
        }
    }
    let t = t.min(384);
    (t, if t > 256 { 256 + (t - 256) / 2 } else { 256 })
}

#[test]
fn strength_of_a_player() {
    let mut good = true;
    for players in 2..=8 {
        let Some(mut g) = match_of(&vec![0; players]) else { return };
        let start = g.players[0].start;
        let info = |g: &Game, t: u16| g.building_info(0, t).map_or(0, |i| i64::from(i.stone + i.boards + 2 * i.gold));
        let (mut ornaments, mut sets) = (0, 0);
        for round in 0..4 {
            g.recompute_strength();
            let all = |g: &Game| {
                let own = g.entities.iter().filter(|e| e.alive && e.owner == 1);
                own.filter_map(|e| match &e.kind {
                    wusel_game::entity::Kind::Building(b) if b.site.is_none() => Some(info(g, b.btype)),
                    _ => None,
                })
                .sum::<i64>()
            };
            let (off, def) = strength(players, all(&g), ornaments, sets);
            let word = |o: i64, d: i64| format!("{} % abroad, {} % at home", o * 100 / 256, d * 100 / 256);
            let ours = (i64::from(g.offence(1)), i64::from(g.defence(1)));
            let exact = ours == (off, def);
            let shown = if exact { word(off, def) } else { format!("{ours:?} for {:?}", (off, def)) };
            good &= row(&format!("strength, {players} players, {sets} sets of ornaments"), &word(off, def), &shown, &word(off, def));
            if players > 2 || round == 3 {
                break;
            }
            // one more set of the twelve ornaments, somewhere
            more_land(&mut g);
            for t in bt::EYECATCHER_FIRST..=bt::EYECATCHER_LAST {
                let near = Spiral::get().up_to(70).iter().map(|e| start.offset(e.dx as i32, e.dy as i32));
                let at = near.into_iter().find(|&p| g.check_build(1, t, p).is_some()).expect("a place for an ornament");
                g.place_finished_building(1, t, at).expect("an ornament");
                ornaments += info(&g, t);
            }
            sets += 1;
        }
    }
    assert!(good, "see the table");
}

#[test]
fn land_of_a_tower() {
    let Some(g) = match_of(&[0, 0]) else { return };
    // (measured on a picture by players: a castle 513, a big tower 455, a small one 430 wide)
    let n = g.numbers();
    let ours = [bt::SMALL_TOWER, bt::BIG_TOWER, bt::CASTLE].map(|t| n.territory_reach(t));
    let mut good = true;
    for (what, wide, ours) in [("small tower", 430, ours[0]), ("big tower", 455, ours[1]), ("castle", 513, ours[2])] {
        let lists = format!("{} % of a castle", wide * 100 / 513);
        let share = ours * 100 / 44;
        let near = (share - wide * 100 / 513).abs() <= 2;
        good &= row(&format!("land, {what} (ours {ours} fields)"), &lists, &if near { lists.clone() } else { format!("{share} % of a castle") }, &lists);
    }
    assert!(good, "see the table");
}
