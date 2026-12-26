// SPDX-License-Identifier: GPL-3.0-or-later

//! Two neighbours who do not like each other.

use crate::common::*;
use crate::ground::{Dir, Pt};
use crate::player::News;
use crate::soldier::Preference;
use crate::sweep::plain;
use crate::{Id, Order, Seat, State};
use wusel_formats_wl::model::Item;

/// Two headquarters 36 apart, with a castle of each in between.
fn neighbours(tribes: [&str; 2], houses: [&str; 2]) -> Option<(State, [Id; 2])> {
    let data = data()?;
    let mut map = plain(&data, 96, 64);
    map.info.players.push(Default::default());
    map.starting_positions = vec![Some((28, 32)), Some((64, 32))];
    let seats = tribes.map(|tribe| {
        let t = data.tribes.iter().position(|t| t.name == tribe).unwrap();
        let start = data.tribes[t].starting_conditions.iter().position(|c| c.script.contains("headquarters")).unwrap();
        Some(Seat { tribe: t as u16, start: start as u16, team: 0 })
    });
    let mut s = State::new(data.clone(), &map, &seats, 3).unwrap();
    let mut ids = Vec::new();
    for (i, at) in [Pt::new(40, 32), Pt::new(54, 32)].into_iter().enumerate() {
        let owner = i as u8 + 1;
        let kind = data.building(houses[i]).unwrap();
        s.conquer_alone(owner, at, 4);
        let former = s.chain_of(kind);
        let id = s.create_building(owner, at, kind, false, former);
        let home = headquarters(&s, owner);
        let door = s.ground.next(s.building(home).at, Dir::SE);
        let from = s.ground.next(at, Dir::SE);
        let dir = if i == 0 { Dir::W } else { Dir::E };
        let dirs = vec![dir; s.ground.distance(from, door) as usize];
        assert!(s.obey(owner, &Order::Road { from, dirs, waterway: false }));
        ids.push(id);
    }
    Some((s, [ids[0], ids[1]]))
}

fn soldiers(s: &State, player: u8) -> usize {
    s.things().filter(|(id, t)| t.owner == player && s.as_soldier(*id).is_some()).count()
}

#[test]
fn attacks() {
    let Some((mut s, [mine, other])) = neighbours(["barbarians", "empire"], ["barbarians_citadel", "empire_sentry"]) else { return };
    let start = [soldiers(&s, 1), soldiers(&s, 2)];
    minutes(&mut s, 6);
    assert_eq!(s.present_soldiers(mine).len(), 12);
    assert_eq!(s.present_soldiers(other).len(), 2);
    assert!(s.players[1].messages.iter().any(|m| matches!(m.news, News::Occupied(_))));
    let at = s.building(other).at;
    assert!(s.sees(1, at));
    let flag = s.ground.next(at, Dir::SE);
    let all = s.attackers(1, flag);
    assert_eq!(all.len(), 11);
    assert!(s.obey(1, &Order::Attack { target: other, soldiers: all[..8].to_vec(), take: true }));
    let mut n = 0;
    while s.ground[at].owner == 2 || s.ground[at].standing.is_none_or(|t| s.as_building(t.id).is_none()) {
        for _ in 0..200 {
            s.step();
        }
        n += 1;
        assert!(n < 90, "still fighting after {} minutes; {} and {} soldiers, {:?}", n / 6, soldiers(&s, 1), soldiers(&s, 2), s.players[1].counts);
    }
    minutes(&mut s, 3);
    let left = [soldiers(&s, 1), soldiers(&s, 2)];
    let [a, b] = [1, 2].map(|p: usize| s.players[p].counts.clone());
    println!("{n} × 10 s; soldiers {start:?} -> {left:?}; {a:?} {b:?}");
    let taken = s.ground[at].standing.unwrap().id;
    assert_eq!(s.owner(taken), 1);
    assert!(s.present_soldiers(taken).len() + s.stationed_soldiers(taken).len() > 0);
    // everybody who is missing was counted
    assert_eq!((start[0] - left[0], start[1] - left[1]), (a.lost as usize, b.lost as usize));
    assert_eq!((a.killed, b.killed), (b.lost, a.lost));
    assert!(s.players[2].messages.iter().any(|m| matches!(m.news, News::Attacked(_))));
    assert!(s.players[2].messages.iter().any(|m| matches!(m.news, News::SiteLost(_))));
    // the rest is at home again
    let home = s.present_soldiers(mine).len() + s.present_soldiers(taken).len();
    assert!(home >= 9 - a.lost.min(8) as usize, "{home} are at home");
}

#[test]
fn a_headquarters_falls() {
    let Some((mut s, [mine, _])) = neighbours(["barbarians", "atlanteans"], ["barbarians_citadel", "atlanteans_guardhouse"]) else { return };
    minutes(&mut s, 6);
    // (heroes)
    for id in s.present_soldiers(mine) {
        s.train_to(id, [3, 5, 0, 2]);
        s.heal(id, 1_000_000);
    }
    let home = headquarters(&s, 2);
    assert!(!s.defeated(2));
    let mut minute = 0;
    while !s.defeated(2) {
        let target = s.ground.region(Pt::new(64, 32), 40).filter_map(|p| s.ground[p].standing).map(|t| t.id).find(|id| s.owner(*id) == 2 && s.as_building(*id).is_some() && s.attackable(*id));
        let Some(target) = target else { break };
        let flag = s.ground.next(s.building(target).at, Dir::SE);
        let all = s.attackers(1, flag);
        if !all.is_empty() {
            s.obey(1, &Order::Attack { target, soldiers: all, take: false });
        }
        minutes(&mut s, 1);
        minute += 1;
        assert!(minute < 60, "{} against {}: {:?}", soldiers(&s, 1), soldiers(&s, 2), s.players[1].counts);
    }
    println!("{minute} minutes, {:?}", s.players[1].counts);
    assert!(s.as_building(home).is_none());
    assert!(s.defeated(2) && !s.defeated(1));
}

#[test]
fn healing_and_swapping() {
    let Some((mut s, [mine, _])) = neighbours(["barbarians", "empire"], ["barbarians_sentry", "empire_sentry"]) else { return };
    minutes(&mut s, 4);
    let one = s.present_soldiers(mine)[0];
    let full = s.soldier(one).health;
    s.soldier_mut(one).health = 1000;
    minutes(&mut s, 1);
    assert!(s.soldier(one).health > 4000 && s.soldier(one).health < full);
    minutes(&mut s, 3);
    assert_eq!(s.soldier(one).health, full);
    // better ones in the headquarters come instead
    let home = headquarters(&s, 1);
    let kind = s.data.tribes[usize::from(s.players[1].tribe)].soldier;
    for _ in 0..3 {
        let at = s.building(home).at;
        let id = s.create_worker(1, kind, at, None);
        s.train_to(id, [2, 3, 0, 1]);
        s.warehouse_takes(home, id);
    }
    assert!(s.obey(1, &Order::Prefer { building: mine, preference: Preference::Heroes }));
    minutes(&mut s, 12);
    let levels: Vec<u32> = s.present_soldiers(mine).iter().map(|x| s.soldier(*x).total()).collect();
    println!("{levels:?}");
    assert!(levels.iter().all(|l| *l == 6), "{levels:?}");
    assert!(s.obey(1, &Order::Soldiers { building: mine, wanted: 1 }));
    minutes(&mut s, 2);
    assert_eq!(s.present_soldiers(mine).len(), 1);
    assert!(s.building(home).warehouse().unwrap().stock(Item::Worker(kind)) > 0);
}

fn site_of(s: &State, at: Pt) -> Id {
    s.ground[at].standing.unwrap().id
}

fn wait(s: &mut State, minutes: u32, what: &str, mut done: impl FnMut(&State) -> bool) -> u32 {
    for n in 0..minutes * 1200 {
        if done(s) {
            return n / 20;
        }
        s.step();
    }
    panic!("{what}: not after {minutes} minutes: {:?}", buildings(s, 1));
}

#[test]
fn better_apart_and_burnt() {
    let Some((mut s, [mine, _])) = neighbours(["barbarians", "empire"], ["barbarians_sentry", "empire_sentry"]) else { return };
    let kind = |s: &State, n: &str| s.data.building(n).unwrap();
    minutes(&mut s, 3);
    // a finished building becomes a better one
    let tavern = build(&mut s, 1, "barbarians_tavern").expect("room for a tavern");
    let (small, big) = (kind(&s, "barbarians_tavern"), kind(&s, "barbarians_inn"));
    let t = wait(&mut s, 15, "tavern", |s| s.building(site_of(s, tavern)).kind == small);
    wait(&mut s, 5, "its workers", |s| s.building(site_of(s, tavern)).production().unwrap().complete());
    let old = site_of(&s, tavern);
    let cook = s.building(old).production().unwrap().positions[0].worker.unwrap();
    assert!(!s.obey(1, &Order::Enhance { building: old, into: small, keep: true }));
    assert!(!s.obey(2, &Order::Enhance { building: old, into: big, keep: true }));
    assert!(s.obey(1, &Order::Enhance { building: old, into: big, keep: true }));
    assert!(s.as_building(old).is_none());
    assert!(s.as_worker(cook).is_some());
    let u = wait(&mut s, 20, "inn", |s| s.building(site_of(s, tavern)).kind == big);
    println!("tavern {t} s, inn {u} s");
    assert_eq!(s.history(site_of(&s, tavern)), [small, big]);
    // and is taken apart again
    let before = stock(&s, 1, "granite") + stock(&s, 1, "blackwood");
    assert!(s.obey(1, &Order::Dismantle { building: site_of(&s, tavern), keep: true }));
    wait(&mut s, 20, "taken apart", |s| s.ground[tavern].standing.is_none());
    minutes(&mut s, 2);
    let after = stock(&s, 1, "granite") + stock(&s, 1, "blackwood");
    println!("granite and blackwood: {before} -> {after}");
    assert_eq!(after, before + 2);
    // burning: with it the way that leads nowhere then
    let at = s.building(mine).at;
    let flag = s.building(mine).flag;
    assert!(s.obey(1, &Order::Remove { id: mine, all: true }));
    assert!(s.as_building(mine).is_none() && s.as_flag(flag).is_none());
    assert!(s.name_of(site_of(&s, at)).contains("destroyed"));
    minutes(&mut s, 3);
    assert!(s.ground[at].standing.is_none());
    let home = headquarters(&s, 1);
    assert!(!s.obey(1, &Order::Remove { id: home, all: true }) || s.as_building(home).is_none());
}

#[test]
fn geologists_and_scouts() {
    let Some((mut s, _)) = neighbours(["barbarians", "empire"], ["barbarians_sentry", "empire_sentry"]) else { return };
    minutes(&mut s, 3);
    let home = s.building(headquarters(&s, 1)).at;
    let t = s.data.terrains.iter().position(|t| t.name == "summer_mountain1").unwrap() as u16;
    let hill = Pt::new(home.x, home.y - 6);
    let coal = s.data.resource("resource_coal").unwrap();
    for p in s.ground.region(hill, 3).collect::<Vec<_>>() {
        let n = &mut s.ground[p];
        n.terrains = [t, t];
        (n.resource, n.amount, n.at_first) = (Some(coal), 15, 15);
    }
    s.ground.recalc_all();
    let flag = s.ground.next(home, Dir::SE);
    let foot = s.ground.region(hill, 3).find(|p| s.ground.caps_for(1, *p) & crate::ground::caps::FLAG != 0).unwrap();
    let steps = crate::ground::Steps::Road { player: 1, caps: crate::ground::caps::WALK };
    let way = s.ground.path(flag, foot, steps, Default::default()).unwrap();
    assert!(s.obey(1, &Order::Road { from: flag, dirs: way.dirs, waterway: false }));
    let foot = s.ground.flag(foot).unwrap();
    assert!(s.obey(1, &Order::Geologist(foot)));
    minutes(&mut s, 6);
    let signs = s.things().filter(|(id, _)| s.as_immovable(*id).is_some_and(|i| s.data.immovables[i.kind.index()].object.name.starts_with("barbarians_resi_coal"))).count();
    println!("{signs} signs");
    assert!(signs > 2);
    assert!(s.players[1].messages.iter().any(|m| matches!(m.news, News::Resource(r, _) if r == coal)));
    // a scout sees more
    let hut = build(&mut s, 1, "barbarians_scouts_hut").unwrap();
    let seen = |s: &State| s.ground.size.points().filter(|p| s.explored(1, *p)).count();
    let before = seen(&s);
    let scouts = s.data.building("barbarians_scouts_hut").unwrap();
    wait(&mut s, 20, "scouts", |s| s.building(site_of(s, hut)).kind == scouts);
    minutes(&mut s, 12);
    println!("explored: {before} -> {}", seen(&s));
    assert!(seen(&s) > before + 50);
}

/// What the players know is in matches saved with any older layout; one of the last layout goes on
/// as if it had been saved today. (The first one did not even know where everybody began, and those
/// before scripts not what a house was before.)
#[test]
fn matches_of_older_layouts_load() {
    use crate::save_layout::{HISTORY, SAVE_FORMAT};
    let Some((mut s, _)) = neighbours(["barbarians", "empire"], ["barbarians_citadel", "empire_sentry"]) else { return };
    minutes(&mut s, 2);
    // it was a list of all nodes before the third
    let mut then = s.clone();
    let nodes = s.ground.size.count();
    then.players.iter_mut().skip(1).for_each(|p| p.as_lists(nodes));
    let saved = |s: &State| {
        let (body, whole) = (bincode::serialize(s).unwrap(), s.save());
        (whole[4..whole.len() - body.len()].to_vec(), body)
    };
    let (lists, pieces) = (saved(&then), saved(&s));
    let current = HISTORY.current().registry();
    let known = |s: &State| -> Vec<_> {
        let of = |p: Pt| [1, 2].map(|n| (s.sees(n, p), s.last_seen(n, p), s.influence_of(n, p)));
        s.ground.size.points().map(of).collect()
    };
    let before = known(&s);
    assert!([0, 1].iter().all(|&n| before.iter().any(|k| k[n].0 && k[n].2 > 0) && before.iter().any(|k| !k[n].0)));
    minutes(&mut s, 2);
    s.forget_names();
    for old in HISTORY.layouts.iter().filter(|l| l.format < SAVE_FORMAT) {
        let (head, body) = if old.format < 3 { &lists } else { &pieces };
        let mut data = old.format.to_le_bytes().to_vec();
        data.extend(head);
        data.extend(HISTORY.convert(body, &current, &old.registry()).unwrap());
        let mut loaded = State::load(&data, s.data.clone()).unwrap();
        assert!(known(&loaded) == before, "layout {}", old.format);
        minutes(&mut loaded, 2);
        loaded.forget_names();
        assert!(old.format < 2 || loaded.hash() == s.hash(), "layout {}", old.format);
    }
}
