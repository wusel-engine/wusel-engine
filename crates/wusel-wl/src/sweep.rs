// SPDX-License-Identifier: GPL-3.0-or-later

//! Every building of every tribe on a plain made for them, with everything
//! they could wish for.

use crate::common::*;
use crate::ground::{Dir, Pt, Steps, Wish, caps};
use crate::{Id, Order, Seat, State};
use wusel_formats_wl::map::{self, Map};
use wusel_formats_wl::model::{BuildingKind, BuildingSize, CritterId, Data, ImmovableId, Item, TerrainKind, WareId, WorkerId, WorkerKind};
use wusel_formats_wl::program::SiteAction;

pub fn plain(data: &Data, w: u16, h: u16) -> Map {
    let count = usize::from(w) * usize::from(h);
    let mut m = Map { info: map::Info { width: w, height: h, ..Default::default() }, ..Default::default() };
    m.info.players.push(Default::default());
    m.starting_positions = vec![Some((w / 2, h / 2))];
    m.max_height_difference = 5;
    m.heights = vec![10; count];
    m.terrain_names = ["summer_meadow1", "summer_mountain1", "summer_water"].map(String::from).to_vec();
    m.terrains = vec![[0, 0]; count];
    m.resources = vec![None; count];
    assert!(data.terrains.iter().any(|t| t.name == "summer_meadow1"));
    m
}

fn terrain(s: &mut State, at: Pt, radius: u32, name: &str) {
    let t = s.data.terrains.iter().position(|t| t.name == name).unwrap() as u16;
    let all: Vec<Pt> = s.ground.region(at, radius).collect();
    for p in all {
        s.ground[p].terrains = [t, t];
    }
}

fn join(s: &mut State, net: &mut Vec<Pt>, flag: Pt) -> bool {
    let mut near = net.clone();
    near.sort_by_key(|p| (s.ground.distance(*p, flag), p.y, p.x));
    for to in near.into_iter().take(12) {
        let Some(path) = s.ground.path(flag, to, Steps::Road { player: 1, caps: caps::WALK }, Wish::default()) else { continue };
        if path.dirs.is_empty() || !s.obey(1, &Order::Road { from: flag, dirs: path.dirs.clone(), waterway: false }) {
            continue;
        }
        net.push(flag);
        let mut at = flag;
        for d in &path.dirs {
            at = s.ground.next(at, *d);
            if s.obey(1, &Order::Flag(at)) {
                net.push(at);
            }
        }
        return true;
    }
    false
}

struct Town {
    state: State,
    buildings: Vec<(Id, String)>,
    /// What grows again every minute.
    things: Vec<(ImmovableId, Pt)>,
    /// And where deer come from.
    deer: Vec<Pt>,
}

fn town(tribe: &str) -> Option<Town> {
    let data = data()?;
    let t = data.tribes.iter().position(|t| t.name == tribe).unwrap();
    let start = data.tribes[t].starting_conditions.iter().position(|c| c.script.contains("headquarters")).unwrap();
    let (w, h) = (128, 128);
    let seat = Seat { tribe: t as u16, start: start as u16, team: 0 };
    let mut s = State::new(data.clone(), &plain(&data, w, h), &[Some(seat)], 7).unwrap();
    let home = headquarters(&s, 1);
    for i in 0..data.wares.len() {
        if data.tribes[t].wares.iter().flatten().any(|x| x.ware.index() == i) {
            s.stock_add(home, Item::Ware(WareId(i as u16)), 400);
        }
    }
    for x in data.tribes[t].workers.iter().flatten() {
        let soldier = x.worker == data.tribes[t].soldier;
        if !soldier && !matches!(data.workers[x.worker.index()].kind, WorkerKind::Ferry) {
            s.stock_add(home, Item::Worker(x.worker), 30);
        }
    }
    s.conquer(1, Pt::new(w / 2, h / 2), 64);
    let mut places: Vec<Pt> = (0..100).map(|i| Pt::new(8 + 12 * (i % 10), 8 + 12 * (i / 10))).collect();
    places.sort_by_key(|p| (s.ground.distance(*p, Pt::new(w / 2, h / 2)), p.y, p.x));
    places.retain(|p| s.ground.distance(*p, Pt::new(w / 2, h / 2)) > 7);
    let mut places = places.into_iter();
    let mut all = Vec::new();
    let (mut things, mut dens) = (Vec::new(), Vec::new());
    let mut net = vec![s.ground.next(Pt::new(w / 2, h / 2), Dir::SE)];
    for (kind, _) in &data.tribes[t].buildings {
        let b = &data.buildings[kind.index()];
        if b.size == Some(BuildingSize::Port) || b.needs_seafaring || b.needs_waterways || b.size.is_none() {
            continue;
        }
        let p = match &b.kind {
            BuildingKind::ProductionSite(p) | BuildingKind::TrainingSite(p, _) => Some(p),
            BuildingKind::MilitarySite(_) => None,
            _ => continue,
        };
        let at = places.next().expect("a place");
        let actions = || p.iter().flat_map(|p| &p.programs).flat_map(|p| &p.program.actions);
        // what it needs around
        if b.size == Some(BuildingSize::Mine) {
            terrain(&mut s, at, 4, "summer_mountain1");
        } else if p.is_some() {
            let pond = s.ground.size.wrap(i32::from(at.x), i32::from(at.y) - 5);
            terrain(&mut s, pond, 2, "summer_water");
            let fish = data.resource("resource_fish").unwrap();
            for q in s.ground.region(pond, 2).collect::<Vec<_>>() {
                let n = &mut s.ground[q];
                (n.resource, n.amount, n.at_first) = (Some(fish), if b.object.name.contains("breeder") { 4 } else { 10 }, 10);
            }
        }
        s.ground.recalc_all();
        for a in actions() {
            if let SiteAction::Mine { resource, radius, .. } = a {
                for q in s.ground.region(at, u32::from(*radius)).collect::<Vec<_>>() {
                    let n = &mut s.ground[q];
                    (n.resource, n.amount, n.at_first) = (Some(*resource), 20, 20);
                }
            }
        }
        if b.enhanced_from.is_none() && !s.can_build(1, *kind, at) {
            println!("  {} cannot stand at {at:?}", b.object.name);
            continue;
        }
        let former = s.chain_of(*kind);
        s.create_building(1, at, *kind, false, former);
        let id = s.ground[at].standing.unwrap().id;
        if s.building(id).production().is_some() {
            s.obey(1, &Order::Endless { building: id, on: true });
        }
        let door = s.ground.next(at, Dir::SE);
        if !join(&mut s, &mut net, door) {
            println!("  {} has no road", b.object.name);
        }
        if p.is_some() && b.size != Some(BuildingSize::Mine) {
            for (n, thing) in ["aspen_summer_old", "aspen_summer_old", "greenland_rocks6", "aspen_summer_old", "bush1", "aspen_summer_old"].iter().enumerate() {
                let q = s.ground.size.wrap(i32::from(at.x) + [-3, -4, -3, -2, -4, 4][n], i32::from(at.y) + [-1, 1, 3, 4, -3, 1][n]);
                if let Some(kind) = data.immovable(thing)
                    && s.standing(q).is_none()
                {
                    s.create_immovable(q, kind, 0);
                }
            }
        }
        let near = |dx: i32, dy: i32| s.ground.size.wrap(i32::from(at.x) + dx, i32::from(at.y) + dy);
        let more: &[(&str, Pt)] = &match b.object.name.as_str() {
            "frisians_aqua_farm" | "frisians_charcoal_burners_house" => vec![("pond_dry", near(3, 3)), ("pond_dry", near(-1, 4)), ("pond_dry", near(3, -2))],
            "amazons_rare_tree_cutters_hut" => vec![("ironwood_amazons_old", near(3, 3)), ("balsa_amazons_old", near(-1, 4)), ("rubber_amazons_old", near(3, -2))],
            "frisians_collectors_house" => vec![("berry_bush_blueberry_ripe", near(3, 3)), ("berry_bush_currant_red_ripe", near(-1, 4))],
            "frisians_beekeepers_house" => vec![("blackrootfield_medium", near(3, 3)), ("cornfield_medium", near(-1, 4)), ("berry_bush_blueberry_medium", near(2, 3)), ("berry_bush_blueberry_medium", near(3, -1))],
            _ => Vec::new(),
        };
        for (thing, q) in more {
            let kind = data.immovable(thing).unwrap_or_else(|| panic!("{thing}"));
            things.push((kind, *q));
        }
        if let Some(poor) = data.terrains.iter().find(|t| t.kind == TerrainKind::Arable && t.enhancement.iter().any(|e| e.0 == "amazons"))
            && b.object.name == "amazons_gardening_center"
        {
            let q = s.ground.size.wrap(i32::from(at.x) + 4, i32::from(at.y));
            terrain(&mut s, q, 2, &poor.name);
        }
        if b.object.name.contains("hunter") {
            dens.push(s.ground.size.wrap(i32::from(at.x) + 3, i32::from(at.y) - 3));
        }
        all.push((id, b.object.name.clone()));
    }
    Some(Town { state: s, buildings: all, things, deer: dens })
}

fn worker_name(s: &State, w: WorkerId) -> &str {
    &s.data.workers[w.index()].object.name
}

#[test]
fn every_building_works() {
    let only = std::env::var("TRIBE").ok();
    let mut idle = Vec::new();
    for tribe in ["barbarians", "empire", "atlanteans", "frisians", "amazons"] {
        if only.as_ref().is_some_and(|o| o != tribe) {
            continue;
        }
        println!("== {tribe}");
        let Some(Town { state: mut s, buildings: all, things, deer }) = town(tribe) else { return };
        let kind = CritterId(s.data.critters.iter().position(|c| c.object.name == "deer").unwrap() as u16);
        let begin = std::time::Instant::now();
        let mut best = vec![0; all.len()];
        for _ in 0..60 {
            for (kind, at) in &things {
                if s.standing(*at).is_none() {
                    s.create_immovable(*at, *kind, 0);
                }
            }
            for at in &deer {
                s.create_critter(*at, kind);
            }
            minutes(&mut s, 1);
            for (i, (id, _)) in all.iter().enumerate() {
                if let Some(p) = s.as_building(*id).and_then(|b| b.production()) {
                    best[i] = best[i].max(p.productivity());
                }
            }
        }
        // a match for `wl-view --save`
        if let Some(folder) = std::env::var_os("WUSEL_WL_SAVES") {
            std::fs::write(std::path::Path::new(&folder).join(format!("{tribe}.wl")), s.save()).unwrap();
        }
        println!("{} ms for an hour; {} things", begin.elapsed().as_millis(), s.things().count());
        for (i, (id, name)) in all.iter().enumerate() {
            let Some(b) = s.as_building(*id) else {
                println!("  {name}: GONE");
                continue;
            };
            if let Some(p) = b.production() {
                let missing: Vec<_> = p.positions.iter().filter(|p| p.worker.is_none()).map(|p| worker_name(&s, p.kind)).collect();
                let queues: Vec<_> = b.queues.iter().map(|q| format!("{}/{}", q.filled(), q.size)).collect();
                let queues = queues.join(" ");
                println!("  {name}: best {} now {} queues {queues} {:?} {}", best[i], p.productivity(), p.report, if missing.is_empty() { String::new() } else { format!("MISSING {missing:?}") });
            } else {
                println!("  {name}: {} soldiers", s.present_soldiers(*id).len());
            }
        }
        idle.extend(all.iter().zip(&best).filter(|(a, b)| **b == 0 && a.1 != "frisians_training_arena" && s.as_building(a.0).is_some_and(|b| b.production().is_some())).map(|(a, _)| a.1.clone()));
        let p = &s.players[1];
        let list = |l: &[u32]| l.iter().enumerate().filter(|x| *x.1 > 0).map(|(i, n)| format!("{} {n}", s.data.wares[i].object.name)).collect::<Vec<_>>().join(", ");
        println!("  made: {}\n  used: {}", list(&p.produced), list(&p.consumed));
        println!("  news: {:?}", p.messages.iter().map(|m| format!("{:?}", m.news)).collect::<std::collections::BTreeSet<_>>());
    }
    assert!(idle.is_empty(), "never did a thing: {idle:?}");
}
