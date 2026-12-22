// SPDX-License-Identifier: GPL-3.0-or-later

//! A look at the whole state for contradictions, for tests and tools. It costs about as much
//! as a hundred frames and changes nothing.

use crate::State;
use crate::arena::ObjId;
use crate::buildings::What;
use crate::data::{GOODS, Good, JOBS, Job};
use crate::figures::Role;
use crate::geometry::Dir;
use crate::object::Kind;
use crate::table::Table;
use crate::wares::WareState;
use crate::world::RoadLook;

impl State {
    /// Everything that does not fit together, in words. Empty when all is well.
    pub fn check(&self) -> Vec<String> {
        let mut faults = Vec::new();
        self.check_map(&mut faults);
        self.check_roads(&mut faults);
        self.check_work(&mut faults);
        self.check_mission(&mut faults);
        for player in 0..self.players.len() {
            self.check_lists(player, &mut faults);
            self.check_stock(player as u8, &mut faults);
        }
        for event in self.events.iter() {
            if !self.exists(event.obj) {
                faults.push(format!("event {} for {:?}, which is gone", event.id, event.obj));
            }
        }
        faults
    }

    fn check_map(&self, faults: &mut Vec<String>) {
        for p in self.world.size().points() {
            if let Some(id) = self.world.object(p) {
                match self.obj(id) {
                    Some(object) if object.pos == p => {}
                    other => faults.push(format!("{p:?}: {id:?} is not here but {:?}", other.map(|o| o.pos))),
                }
            }
            for &id in self.world.figures(p) {
                match self.obj(id) {
                    Some(object) if object.pos == p => {}
                    other => faults.push(format!("{p:?}: somebody {id:?} is at {:?}", other.map(|o| o.pos))),
                }
            }
        }
        for (id, object) in self.objects() {
            let p = object.pos;
            let lost = match &object.kind {
                Kind::Road(_) | Kind::Ware(_) | Kind::Figure(_) => false,
                Kind::Animal(_) | Kind::BurnedWarehouse(_) => !self.world.figures(p).contains(&id),
                _ => self.world.object(p) != Some(id),
            };
            if lost {
                faults.push(format!("{id:?} should be at {p:?}: {:?}", object.kind));
            }
        }
    }

    fn check_roads(&self, faults: &mut Vec<String>) {
        let mut pieces = 0;
        for (id, object) in self.objects() {
            if let Some(node) = object.node() {
                for road in node.routes.into_iter().flatten() {
                    if !self.exists(road) || !self.road(road).ends.contains(&id) {
                        faults.push(format!("{id:?} leads to a road {road:?} that does not know it"));
                    }
                }
            }
            let Kind::Road(road) = &object.kind else { continue };
            pieces += road.len();
            let mut p = object.pos;
            for &dir in &road.route {
                if self.world.road(p, dir) == RoadLook::None {
                    faults.push(format!("road {id:?} is missing on the map at {p:?}"));
                }
                p = self.world.next(p, dir);
            }
            for (end, at, dir) in
                [(road.ends[0], object.pos, road.dir_at(false)), (road.ends[1], p, road.dir_at(true))]
            {
                if !self.exists(end) || self.pos(end) != at || self.node(end).routes[dir as usize] != Some(id) {
                    faults.push(format!("road {id:?} does not end at {end:?} on {at:?}"));
                }
            }
            for carrier in road.carriers.into_iter().flatten() {
                let works_here = matches!(self.obj(carrier).map(|o| &o.kind), Some(Kind::Figure(f))
                    if matches!(&f.role, Role::Carrier(c) if c.road == Some(id)));
                if !works_here {
                    faults.push(format!("road {id:?}: {carrier:?} does not work here"));
                }
            }
        }
        let on_map = |p| Dir::ALL[3..].iter().filter(move |&&d| self.world.road(p, d) != RoadLook::None).count();
        let on_map: usize = self.world.size().points().map(on_map).sum();
        if on_map != pieces {
            faults.push(format!("{on_map} pieces of road on the map, but the roads have {pieces}"));
        }
    }

    /// Everybody at work belongs to one place, animal and node outside, and these know him.
    fn check_work(&self, faults: &mut Vec<String>) {
        let mut reserved = vec![0u32; self.world.size().count()];
        for (id, object) in self.objects() {
            let figure = match &object.kind {
                Kind::Figure(figure) => figure,
                Kind::Building(b) => {
                    if let What::Usual(usual) = &b.what
                        && let Some(worker) = usual.worker
                        && !matches!(self.obj(worker).map(|o| &o.kind), Some(Kind::Figure(f))
                            if matches!(&f.role, Role::Worker(w) if w.building == Some(id)))
                    {
                        faults.push(format!("{worker:?} does not work in {:?} {id:?}", b.typ));
                    }
                    continue;
                }
                Kind::Animal(animal) => {
                    for who in [animal.hunter, animal.skinner].into_iter().flatten() {
                        let after_it = matches!(self.obj(who).map(|o| &o.kind), Some(Kind::Figure(f))
                            if matches!(&f.role, Role::Worker(w) if w.task.animal == Some(id)));
                        if !after_it {
                            faults.push(format!("nobody {who:?} is after the animal {id:?}"));
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            let place = match &figure.role {
                Role::Worker(worker) => {
                    if let Some(building) = worker.building {
                        let known = matches!(self.obj(building).map(|o| &o.kind), Some(Kind::Building(b))
                            if matches!(&b.what, What::Usual(u) if u.worker == Some(id)));
                        if !known {
                            faults.push(format!("{building:?} does not know its worker {id:?}"));
                        }
                    }
                    if let Some(animal) = worker.task.animal {
                        let known = matches!(self.obj(animal).map(|o| &o.kind), Some(Kind::Animal(a))
                            if a.hunter == Some(id) || a.skinner == Some(id));
                        if !known {
                            faults.push(format!("the animal {animal:?} does not know {id:?}"));
                        }
                    }
                    worker.reserves()
                }
                Role::FlagWorker(worker) => {
                    let listed = self.player(figure.player).flag_workers.contains(&id);
                    if listed != worker.flag.is_some() || worker.flag.is_some_and(|flag| !self.is_flag(flag)) {
                        faults.push(format!("{id:?} works at {:?}, listed: {listed}", worker.flag));
                    }
                    worker.reserves()
                }
                _ => None,
            };
            if let Some(p) = place {
                reserved[self.world.index(p)] += 1;
            }
        }
        for p in self.world.size().points() {
            let by = reserved[self.world.index(p)];
            if by != u32::from(self.world.reserved(p)) {
                faults.push(format!("{p:?} is reserved {by} times, the map says {}", self.world.reserved(p)));
            }
        }
    }

    fn check_lists(&self, player: usize, faults: &mut Vec<String>) {
        let own = &self.players[player];
        let lists = [&own.sites, &own.military, &own.warehouses, &own.harbors, &own.roads, &own.wares];
        let usual = own.usual.0.iter();
        let wanted: Vec<ObjId> = own.jobs_wanted.iter().map(|j| j.place).collect();
        let others = [&own.flag_workers, &own.ships, &wanted];
        for (i, list) in lists.into_iter().chain(others).chain(usual).enumerate() {
            for &id in list {
                if !self.exists(id) {
                    faults.push(format!("player {player}: list {i} has {id:?}, which is gone"));
                }
            }
        }
        for (id, object) in self.objects() {
            let Kind::Ware(ware) = &object.kind else { continue };
            for place in [ware.goal, ware.location].into_iter().flatten() {
                if !self.exists(place) {
                    faults.push(format!("ware {id:?} ({:?}) knows {place:?}, which is gone", ware.state));
                }
            }
            if !self.players.iter().any(|p| p.wares.contains(&id)) {
                faults.push(format!("ware {id:?} belongs to nobody"));
            }
        }
    }

    /// The stock of a player is kept by hand; count again.
    fn check_stock(&self, player: u8, faults: &mut Vec<String>) {
        let own = self.player(player);
        let mut goods = Table::<u32, GOODS>::default();
        let mut people = Table::<u32, JOBS>::default();
        let mut inside = Vec::new();
        for (_, object) in self.objects() {
            match &object.kind {
                Kind::Building(b) if b.node.player == player => match &b.what {
                    What::Warehouse(w) => {
                        inside.extend(b.garrison.leaving.iter().copied());
                        for good in Good::ALL {
                            goods[good] += w.visual.goods[good];
                        }
                        for job in Job::ALL {
                            people[job] += w.visual.people[job];
                            people[job] += job.rank().map_or(0, |rank| w.reserve[rank]);
                        }
                    }
                    What::Usual(u) => {
                        for (&good, &count) in b.typ.info().goods.iter().zip(&u.goods) {
                            goods[good.counted()] += u32::from(count);
                        }
                    }
                    What::Military(_) => {}
                },
                Kind::BurnedWarehouse(b) if b.player == player => {
                    for job in Job::ALL {
                        people[job] += b.people[job];
                    }
                }
                _ => {}
            }
        }
        for &id in &own.wares {
            if self.exists(id) && !matches!(self.ware(id).state, WareState::InWarehouse) {
                goods[self.ware(id).good.counted()] += 1;
            }
        }
        for (id, object) in self.objects() {
            // Between two frames a command may have left somebody who ends with the next one.
            if let Kind::Figure(f) = &object.kind
                && f.player == player
                && !self.events.kill.contains(&id)
                && (f.belongs_to_warehouse() || !inside.contains(&id))
            {
                if f.job == Job::BoatCarrier {
                    people[Job::Helper] += 1;
                    goods[Good::Boat] += 1;
                } else {
                    people[f.job] += 1;
                }
            }
        }
        for good in Good::ALL {
            if goods[good] != own.stock.goods[good] {
                let (is, says) = (goods[good], own.stock.goods[good]);
                faults.push(format!("player {player}: {is} of {good:?}, the stock says {says}"));
            }
        }
        for job in Job::ALL {
            if people[job] != own.stock.people[job] {
                let (is, says) = (people[job], own.stock.people[job]);
                faults.push(format!("player {player}: {is} of {job:?}, the stock says {says}"));
            }
        }
    }
}
