// SPDX-License-Identifier: GPL-3.0-or-later

//! Geologists, pioneers, thieves and healers, donkeys, and what miners eat.

use super::*;
use crate::building::status::Idle;
use crate::objects::Object;

fn work(ids: &[MovableId], to: Pos) -> Command {
    Command::Work { movables: ids.to_vec(), at: Some(to) }
}

/// Runs in steps of a second with saving and loading now and then.
fn go_on(s: &mut State, seconds: u32) {
    for second in 0..seconds {
        run(s, 1);
        if second % 11 == 5 {
            let mut loaded = State::load(&s.save()).unwrap();
            run(s, 1);
            run(&mut loaded, 1);
            assert_eq!(loaded.hash(), s.hash(), "second {second}");
            *s = loaded;
        }
    }
    check(s);
}

fn signs(s: &mut State) -> Vec<(Pos, Resource, u8)> {
    s.with(|w| {
        let places = (0..(SIZE * SIZE) as usize).map(|t| w.place(t));
        let sign = |p: Pos| {
            w.objects_at(p).find_map(|o| match o {
                Object::Sign { resource, amount } => Some((p, *resource, *amount)),
                _ => None,
            })
        };
        places.filter_map(sign).collect()
    })
    .unwrap()
}

#[test]
fn geologists_put_signs() {
    let mountain = |p: Pos| (70..90).contains(&p.x) && (40..60).contains(&p.y);
    let mut s = meadow(|p| match mountain(p) {
        true if p.x < 80 => Tile { landscape: Landscape::Mountain, resource: Resource::Coal, amount: 30, height: 0 },
        true => Tile { landscape: Landscape::Mountain, ..Default::default() },
        false => Tile::default(),
    });
    let ids = s
        .with(|w| {
            settle(w, 0, at(50, 50));
            people(w, 0, MovableKind::Geologist, 2, at(60, 45))
        })
        .unwrap();
    // only told to go there, they do not work
    s.apply(0, &Command::Move { movables: ids.clone(), to: at(78, 50) }).unwrap();
    go_on(&mut s, 30);
    assert_eq!(signs(&mut s), []);
    s.apply(0, &Command::Work { movables: ids.clone(), at: None }).unwrap();
    go_on(&mut s, 60);
    let found = signs(&mut s);
    assert!(found.len() > 12, "{found:?}");
    for (p, resource, amount) in &found {
        let expected = if p.x < 80 { (Resource::Coal, 30) } else { (Resource::Nothing, 0) };
        assert!(mountain(*p) && (*resource, *amount) == expected, "{p:?} {resource:?} {amount}");
    }
    assert!(found.iter().any(|f| f.1 == Resource::Coal) && found.iter().any(|f| f.1 != Resource::Coal));
    // told to stop, they stop
    s.apply(0, &Command::Halt { movables: ids.clone() }).unwrap();
    run(&mut s, 2);
    let count = signs(&mut s).len();
    run(&mut s, 20);
    assert_eq!(signs(&mut s).len(), count);
    // when all is done they stand around, and the marks are gone
    s.apply(0, &work(&ids, at(80, 50))).unwrap();
    let is_idle = |s: &State| ids.iter().all(|&id| match &s.movables.get(id).unwrap().job {
        Job::Unit(u) => u.order.is_none() && u.goes_to.is_none() && u.work.now.is_none(),
        _ => false,
    });
    assert!(run_until(&mut s, 300, is_idle));
    assert!(signs(&mut s).len() >= 95, "{}", signs(&mut s).len());
    s.with(|w| {
        let marked = (0..(SIZE * SIZE) as usize).map(|t| w.place(t)).filter(|&p| w.g.is_marked(p));
        assert_eq!(marked.count(), 0);
    });
}

/// They vanish after a while, or never with the option for it. A house takes them away.
#[test]
fn signs_stay() {
    let mut left = Vec::new();
    for stay in [false, true] {
        let mut s = meadow(|_| Tile { landscape: Landscape::Mountain, ..Default::default() });
        s.options.signs_stay = stay;
        s.with(|w| (30..40).for_each(|x| w.put_sign(at(x, 30)))).unwrap();
        assert_eq!(signs(&mut s).len(), 10);
        run(&mut s, 600);
        left.push(signs(&mut s).len());
        s.with(|w| w.remove_signs(at(30, 30))).unwrap();
        assert_eq!(signs(&mut s).len(), left[usize::from(stay)].saturating_sub(1));
    }
    assert_eq!(left, [0, 10]);
}

#[test]
fn pioneers_take_land() {
    let mut s = village();
    let ids = s.with(|w| people(w, 0, MovableKind::Pioneer, 2, at(80, 52))).unwrap();
    let mine = |s: &mut State| {
        s.with(|w| (0..(SIZE * SIZE) as usize).filter(|&t| w.owner(w.place(t)) == Some(0)).count()).unwrap()
    };
    let before = mine(&mut s);
    s.apply(0, &Command::Move { movables: ids.clone(), to: at(105, 52) }).unwrap();
    go_on(&mut s, 30);
    assert_eq!(mine(&mut s), before, "going there is not enough");
    s.apply(0, &work(&ids, at(105, 52))).unwrap();
    go_on(&mut s, 60);
    let after = mine(&mut s);
    assert!(after > before + 40, "{before} {after}");
    assert_eq!(s.with(|w| w.owner(at(105, 52))), Some(Some(0)));
    // land that a tower of somebody else holds is safe
    let (theirs, foreign) = s
        .with(|w| {
            settle(w, 1, at(120, 110));
            let tiles = |w: &World<'_>| w.partition(w.partition_at(at(120, 110))).unwrap().tiles;
            (people(w, 0, MovableKind::Pioneer, 1, at(120, 90)), tiles(w))
        })
        .unwrap();
    s.apply(0, &work(&theirs, at(120, 100))).unwrap();
    go_on(&mut s, 60);
    s.with(|w| assert_eq!(w.partition(w.partition_at(at(120, 110))).unwrap().tiles, foreign));
    // on the own land they may become carriers again, elsewhere not
    let convert = Command::Convert { from: MovableKind::Pioneer, to: MovableKind::Bearer, count: 9, at: at(80, 52) };
    let away = |s: &State| {
        let owner = |m: &crate::movable::Movable| s.land().and_then(|l| crate::ground::Ground::owner(l, m.pos));
        s.movables.iter().filter(|m| m.kind == MovableKind::Pioneer && owner(m) != Some(0)).count()
    };
    let abroad = away(&s);
    let _ = s.apply(0, &convert);
    assert_eq!(s.with(|w| w.count_movables(0, MovableKind::Pioneer)), Some(abroad));
}

/// Two villages; player 1 has goods, a site that got some of its goods, and
/// carriers.
fn two_villages() -> (State, BuildingId) {
    let mut s = village();
    let site = s
        .with(|w| {
            settle(w, 1, at(114, 50));
            people(w, 1, MovableKind::Bearer, 6, at(125, 66));
            w.add_building(1, BuildingKind::SmallResidence, at(118, 70), false).unwrap()
        })
        .unwrap();
    (s, site)
}

#[test]
fn thieves_bring_goods_home() {
    let (mut s, _) = two_villages();
    let ids = s
        .with(|w| {
            goods(w, at(104, 40), Good::Gold, 2);
            goods(w, at(60, 40), Good::Coal, 1);
            people(w, 0, MovableKind::Thief, 3, at(68, 40))
        })
        .unwrap();
    let gold = |s: &mut State, player: u8| {
        s.with(|w| {
            let mut homes = w.s.economy.partitions.ids::<PartitionId>();
            homes.retain(|&h| w.partition(h).unwrap().player == Some(player));
            homes.into_iter().map(|h| w.goods_offered(h, Good::Gold)).sum::<u32>()
        })
        .unwrap()
    };
    assert_eq!((gold(&mut s, 0), gold(&mut s, 1)), (0, 2));
    s.apply(0, &work(&ids, at(106, 42))).unwrap();
    let carries = |s: &State| ids.iter().any(|&id| s.movables.get(id).unwrap().carries == Some(Good::Gold));
    assert!(run_until(&mut s, 60, carries));
    check(&mut s);
    go_on(&mut s, 90);
    assert_eq!((gold(&mut s, 0), gold(&mut s, 1)), (2, 0));
    // the own goods are never touched, and those of allies neither
    s.apply(0, &work(&ids, at(60, 42))).unwrap();
    go_on(&mut s, 30);
    s.with(|w| assert_eq!(w.stack_size(at(60, 40), Good::Coal), 1));
    s.players[1].team = 0;
    s.with(|w| goods(w, at(104, 40), Good::Gold, 2));
    s.apply(0, &work(&ids, at(106, 42))).unwrap();
    go_on(&mut s, 60);
    assert_eq!(gold(&mut s, 1), 2);
}

#[test]
fn a_thief_who_dies_drops_the_loot() {
    let (mut s, _) = two_villages();
    let id = s
        .with(|w| {
            goods(w, at(110, 44), Good::Gold, 1);
            people(w, 0, MovableKind::Thief, 1, at(75, 40))[0]
        })
        .unwrap();
    s.apply(0, &work(&[id], at(110, 44))).unwrap();
    assert!(run_until(&mut s, 60, |s| s.movables.get(id).unwrap().carries.is_some()));
    run(&mut s, 1);
    s.with(|w| w.kill(id));
    let around = || crate::geo::rings(at(110, 44), 0, 12);
    let lying = s.with(|w| around().map(|p| w.stack_size(p, Good::Gold) as u32).sum::<u32>());
    assert_eq!(lying, Some(1));
    check(&mut s);
}

/// A site from which goods are stolen again and again is still finished.
#[test]
fn a_robbed_site_is_finished() {
    let (mut s, site) = two_villages();
    let thieves = s
        .with(|w| {
            for i in 0..3 {
                goods(w, at(128 + 2 * i, 60), Good::Plank, 8);
                goods(w, at(128 + 2 * i, 62), Good::Stone, 8);
            }
            goods(w, at(128, 58), Good::Hammer, 3);
            goods(w, at(130, 58), Good::Blade, 3);
            people(w, 1, MovableKind::Bearer, 8, at(120, 80));
            people(w, 0, MovableKind::Thief, 2, at(80, 60))
        })
        .unwrap();
    let mut stolen = 0;
    for _ in 0..40 {
        if s.buildings.get(site).unwrap().is_finished() {
            break;
        }
        let _ = s.apply(0, &work(&thieves, s.buildings.get(site).unwrap().pos));
        for _ in 0..30 {
            run(&mut s, 1);
            check(&mut s);
        }
        // the thieves are quick today
        s.with(|w| {
            let stacks: Vec<Key> = w.s.buildings.get(site).unwrap().requests().collect();
            for key in stacks.into_iter().take(1) {
                if let Some(r) = w.s.economy.requests.get(key).copied()
                    && stolen < 6
                {
                    stolen += u32::from(w.steal_good(r.at, 0).is_some());
                }
            }
        });
        check(&mut s);
    }
    assert!(stolen >= 2, "{stolen}");
    assert!(run_until(&mut s, 600, |s| s.buildings.get(site).unwrap().is_finished()), "{:?}", s.buildings.get(site));
    check(&mut s);
}

#[test]
fn healers_heal() {
    let mut s = village();
    let (house, wounded, healthy) = s
        .with(|w| {
            let house = w.add_building(0, BuildingKind::Hospital, at(60, 70), true).unwrap();
            people(w, 0, MovableKind::Bearer, 5, at(50, 62));
            let wounded = people(w, 0, MovableKind::Swordsman1, 4, at(66, 60));
            // far outside of the work area
            let far = people(w, 0, MovableKind::Geologist, 1, at(30, 35));
            (house, [wounded, far].concat(), people(w, 0, MovableKind::Pikeman1, 1, at(66, 64))[0])
        })
        .unwrap();
    let has_worker = |s: &State| s.buildings.get(house).unwrap().worker.is_some();
    assert!(run_until(&mut s, 60, has_worker));
    // (and goes there)
    assert!(run_until(&mut s, 60, |s| s.read().unwrap().why_idle(house) == Some(Idle::NoPatients)));
    for (i, &id) in wounded.iter().enumerate() {
        s.movables.get_mut(id).unwrap().health = 4000 * (i as i32 + 1);
    }
    let place = s.movables.get(healthy).unwrap().pos;
    let health = |s: &State, i: usize| s.movables.get(wounded[i]).unwrap().health;
    assert!(run_until(&mut s, 60, |s| health(s, 0) == 101_000), "the weakest is the first");
    assert_eq!(health(&s, 3), 16_000);
    go_on(&mut s, 90);
    let all: Vec<i32> = (0..5).map(|i| health(&s, i)).collect();
    assert_eq!(all, [101_000, 101_000, 101_000, 101_000, 20_000]);
    assert!(s.movables.get(healthy).unwrap().pos.distance(place) < 8, "nobody called this one");
    // a guest who comes by without being called
    let door = s.with(|w| {
        let b = w.s.buildings.get(house).unwrap();
        b.pos.plus(b.data().heal)
    });
    s.apply(0, &Command::Move { movables: vec![wounded[4]], to: door.unwrap() }).unwrap();
    assert!(run_until(&mut s, 90, |s| health(s, 4) == 21_000));
    // the house falls while somebody is on the way
    s.movables.get_mut(wounded[1]).unwrap().health = 5_000;
    run(&mut s, 4);
    s.apply(0, &Command::DestroyBuilding { building: house }).unwrap();
    run(&mut s, 20);
    check(&mut s);
}

#[test]
fn healers_wait_for_orders_to_end() {
    use crate::movable::units::Mode;
    let mut s = village();
    let (house, one) = s
        .with(|w| {
            let house = w.add_building(0, BuildingKind::Hospital, at(60, 70), true).unwrap();
            people(w, 0, MovableKind::Bearer, 5, at(50, 62));
            (house, people(w, 0, MovableKind::Swordsman1, 1, at(66, 60))[0])
        })
        .unwrap();
    assert!(run_until(&mut s, 60, |s| s.buildings.get(house).unwrap().worker.is_some()));
    // back and forth in front of the house for as long as the player wants
    let to = s.movables.get(one).unwrap().pos.plus((8, 0));
    s.apply(0, &Command::MoveAs { movables: vec![one], to, mode: Mode::Patrol }).unwrap();
    s.movables.get_mut(one).unwrap().health = 20_000;
    run(&mut s, 60);
    assert_eq!(s.movables.get(one).unwrap().health, 20_000);
    s.apply(0, &Command::Halt { movables: vec![one] }).unwrap();
    assert!(run_until(&mut s, 60, |s| s.movables.get(one).unwrap().health == 101_000));
    check(&mut s);
}

#[test]
fn donkeys_grow_and_leave_the_farm() {
    for &kind_of_people in People::ALL {
        let land = S3Ground::new(SIZE, SIZE, 1, |_| Tile::default());
        let players = vec![Player::new(kind_of_people, 0)];
        let mut s = State::new(land, players, Options { players_lose: false, ..Default::default() }, 5);
        let farm = s
            .with(|w| {
                settle(w, 0, at(50, 50));
                for i in 0..3 {
                    goods(w, at(56 + 2 * i, 62), Good::Crop, 8);
                    goods(w, at(56 + 2 * i, 64), Good::Water, 8);
                }
                people(w, 0, MovableKind::Bearer, 8, at(50, 66));
                w.add_building(0, BuildingKind::DonkeyFarm, at(62, 74), true).unwrap()
            })
            .unwrap();
        let donkeys = |s: &State| s.movables.iter().filter(|m| m.kind == MovableKind::Donkey).count();
        go_on(&mut s, 120);
        let animals = s.buildings.get(farm).unwrap().animals().count();
        assert!((1..=2).contains(&animals) && donkeys(&s) == 0, "{animals}, {}", donkeys(&s));
        assert!(run_until(&mut s, 1200, |s| donkeys(s) == 2), "{kind_of_people:?}: {:?}", s.buildings.get(farm));
        println!("{kind_of_people:?}: two donkeys after {} s", s.now / 1000);
        check(&mut s);
    }
}

#[test]
fn miners_like_their_favourite_food() {
    let rock = Tile { landscape: Landscape::Mountain, resource: Resource::IronOre, amount: 9, height: 0 };
    let mut s = meadow(|_| rock);
    // iron miners prefer meat
    for (food, pieces, y) in [(Good::Meat, 10, 60), (Good::Bread, 2, 75), (Good::Fish, 2, 90)] {
        s.with(|w| {
            w.take_tiles(0, &(40..110).flat_map(|y| (50..100).map(move |x| at(x, y))).collect::<Vec<_>>());
            let mine = w.add_building(0, BuildingKind::IronMine, at(70, y), true).unwrap();
            let miner = w.add_movable(MovableKind::Miner, 0, at(85, y));
            w.worker_comes(mine, miner);
            let count = |w: &mut World<'_>| (0..30).take_while(|_| crate::building::mine::eat(w, mine)).count();
            assert_eq!(count(w), 10, "a new mine");
            let b = w.s.buildings.get(mine).unwrap();
            let stack = b.data().wants.iter().find(|x| x.good == Some(food)).unwrap();
            let p = b.pos.plus(stack.at);
            assert!(w.put_good(p, food));
            assert_eq!(count(w), pieces, "{food:?}");
            w.kill(miner);
            w.destroy_building(mine, None);
        });
    }
}

/// What a thief takes right behind the border lies on the first own land he comes to, for
/// everybody there. He takes it no second time.
#[test]
fn a_theft_at_the_own_border() {
    let (mut s, _) = two_villages();
    let (x, id, home) = s
        .with(|w| {
            let y = 45;
            let x = (50..114).find(|&x| w.owner(at(x, y)) == Some(1)).expect("a border");
            goods(w, at(x + 2, y), Good::Gold, 1);
            let own = (50..x).rev().find(|&x| w.owner(at(x, y)) == Some(0)).unwrap();
            let id = people(w, 0, MovableKind::Thief, 1, at(own - 6, y))[0];
            (x, id, w.s.movables.get(id).unwrap().pos)
        })
        .unwrap();
    s.apply(0, &work(&[id], at(x + 2, 45))).unwrap();
    assert!(run_until(&mut s, 60, |s| s.movables.get(id).unwrap().carries == Some(Good::Gold)));
    assert!(run_until(&mut s, 60, |s| s.movables.get(id).unwrap().carries.is_none()));
    let lies = |s: &mut State| {
        s.with(|w| {
            let near = crate::geo::rings(at(x, 45), 0, 40).filter(|&p| w.stack_size(p, Good::Gold) > 0);
            near.map(|p| (p, w.owner(p))).collect::<Vec<_>>()
        })
        .unwrap()
    };
    // he carries it over the border to where he was when he was sent, and lets go of it at once
    let [(place, Some(0))] = lies(&mut s)[..] else { panic!("{:?}", lies(&mut s)) };
    assert!(place.distance(home) <= 2, "{place:?}, sent from {home:?}");
    go_on(&mut s, 60);
    assert_eq!(lies(&mut s), [(place, Some(0))]);
}

/// Another order on the way home: the loot goes where he goes, and is free there.
#[test]
fn a_thief_carries_his_loot_where_he_is_sent() {
    let (mut s, _) = two_villages();
    let (loot, id, goal) = s
        .with(|w| {
            let x = (50..114).find(|&x| w.owner(at(x, 45)) == Some(1)).expect("a border");
            let own = (50..x).rev().find(|&x| w.owner(at(x, 45)) == Some(0)).unwrap();
            goods(w, at(x + 2, 45), Good::Gold, 1);
            let id = people(w, 0, MovableKind::Thief, 1, at(own - 3, 45))[0];
            (at(x + 2, 45), id, at(own - 10, 45))
        })
        .unwrap();
    s.apply(0, &work(&[id], loot)).unwrap();
    assert!(run_until(&mut s, 60, |s| s.movables.get(id).unwrap().carries == Some(Good::Gold)));
    s.apply(0, &work(&[id], goal)).unwrap();
    assert!(run_until(&mut s, 60, |s| s.movables.get(id).unwrap().carries.is_none()));
    let place = s.movables.get(id).unwrap().pos;
    assert!(place.distance(goal) <= 2, "{place:?}, sent to {goal:?}");
}
