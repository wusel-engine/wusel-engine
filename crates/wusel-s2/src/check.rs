// SPDX-License-Identifier: GPL-3.0-or-later

//! A look at the whole state for contradictions, for tests and tools. It costs about as much
//! as a hundred frames and changes nothing.

use crate::State;
use crate::arena::ObjId;
use crate::buildings::{Building, What};
use crate::data::{BuildingType, GOODS, Good, JOBS, Job, RANKS};
use crate::figures::soldier::{Act, Soldier, Task};
use crate::figures::{Phase, Role};
use crate::geometry::Dir;
use crate::object::Kind;
use crate::ships::ShipState;
use crate::table::Table;
use crate::wares::WareState;
use crate::world::RoadLook;

impl State {
    /// Everything that does not fit together, in words. Empty when all is well.
    pub fn check(&self) -> Vec<String> {
        let mut faults = Vec::new();
        self.check_map(&mut faults);
        self.check_roads(&mut faults);
        self.check_soldiers(&mut faults);
        self.check_queues(&mut faults);
        self.check_ships(&mut faults);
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
                Kind::Road(_) | Kind::Ware(_) | Kind::Figure(_) | Kind::Stone(_) => false,
                Kind::Animal(_) | Kind::BurnedWarehouse(_) | Kind::Fight(_) | Kind::Ship(_) => {
                    !self.world.figures(p).contains(&id)
                }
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

    /// Whoever has stopped on a road stands before a fight, or behind somebody who does.
    fn check_queues(&self, faults: &mut Vec<String>) {
        let waits = |id: ObjId| match &self.get(id).kind {
            Kind::Figure(figure) if figure.waiting => Some(self.world.next(self.pos(id), figure.walk.dir)),
            _ => None,
        };
        for (id, _) in self.objects() {
            let Some(before) = waits(id) else { continue };
            let mut nodes = vec![before];
            let mut i = 0;
            let blocked = loop {
                let Some(&p) = nodes.get(i) else { break false };
                if self.fight_blocks(p) {
                    break true;
                }
                for next in self.world.figures(p).iter().filter_map(|&other| waits(other)) {
                    if !nodes.contains(&next) {
                        nodes.push(next);
                    }
                }
                i += 1;
            };
            if !blocked {
                faults.push(format!("{id:?} at {:?} waits for nothing at {before:?}", self.pos(id)));
            }
        }
    }

    /// Ships, their cargo, and what waits for them in the harbours.
    fn check_ships(&self, faults: &mut Vec<String>) {
        let on_map = |id| self.world.figures(self.pos(id)).contains(&id);
        let mut aboard = Vec::new();
        for (id, object) in self.objects() {
            match &object.kind {
                Kind::Ship(ship) => {
                    if !self.player(ship.player).ships.contains(&id) {
                        faults.push(format!("the ship {id:?} belongs to nobody"));
                    }
                    if ship.is_idle() && !(ship.figures.is_empty() && ship.wares.is_empty()) {
                        faults.push(format!("the idle ship {id:?} has cargo"));
                    }
                    if ship.is_idle() || ship.lost {
                        if ship.walk.timer.is_some() {
                            faults.push(format!("the ship {id:?} has nothing to do, but a timer runs"));
                        }
                    } else if ship.walk.timer.is_none()
                        && !matches!(ship.state, ShipState::ExpeditionWaiting | ShipState::AttackWaiting)
                    {
                        faults.push(format!("the ship {id:?} hangs in {:?}", ship.state));
                    }
                    aboard.extend_from_slice(&ship.figures);
                    for &ware in &ship.wares {
                        if !self.exists(ware) || self.ware(ware).state != WareState::OnShip {
                            faults.push(format!("the ware {ware:?} is not aboard {id:?}"));
                        }
                    }
                }
                Kind::Building(b) if b.typ == BuildingType::HarborBuilding => {
                    let harbor = self.harbor(id);
                    for &ware in &harbor.wares {
                        if !self.exists(ware)
                            || self.ware(ware).state != WareState::WaitingForShip
                            || self.ware(ware).location != Some(id)
                        {
                            faults.push(format!("the ware {ware:?} does not wait in the harbour {id:?}"));
                        }
                    }
                    for &(figure, _) in harbor.people.iter().chain(&harbor.soldiers) {
                        if !self.exists(figure) || on_map(figure) {
                            faults.push(format!("{figure:?} does not wait in the harbour {id:?}"));
                        }
                    }
                }
                _ => {}
            }
        }
        for (id, object) in self.objects() {
            if let Kind::Figure(figure) = &object.kind
                && figure.on_ship != aboard.contains(&id)
            {
                faults.push(format!("{id:?} is aboard a ship: {}, but no ship knows that", figure.on_ship));
            }
        }
        if let Some(&id) = aboard.iter().find(|&&id| !self.exists(id) || on_map(id)) {
            faults.push(format!("{id:?} is aboard a ship and somewhere else"));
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
            // Whoever is on the list of the dead goes at the end of the frame.
            if !self.players.iter().any(|p| p.wares.contains(&id)) && !self.events.kill.contains(&id) {
                faults.push(format!("ware {id:?} belongs to nobody"));
            }
        }
    }

    /// Soldiers and buildings know each other from both sides, and so do enemies.
    fn check_soldiers(&self, faults: &mut Vec<String>) {
        for (id, object) in self.objects() {
            match &object.kind {
                Kind::Building(building) => self.check_garrison(id, building, faults),
                Kind::Fight(fight) => {
                    for fighter in fight.fighters.into_iter().flatten() {
                        let here = self.is_figure(fighter) && self.pos(fighter) == object.pos;
                        if !here || self.world.figures(object.pos).contains(&fighter) {
                            faults.push(format!("fight {id:?}: {fighter:?} is not in it"));
                        }
                    }
                }
                Kind::Figure(figure) if !self.events.kill.contains(&id) => {
                    if let Role::Soldier(soldier) = &figure.role {
                        self.check_soldier(id, figure.phase, soldier, faults);
                    }
                }
                _ => {}
            }
        }
    }

    fn check_garrison(&self, id: ObjId, building: &Building, faults: &mut Vec<String>) {
        let player = building.node.player;
        let garrison = &building.garrison;
        let mut fault = |what: &str, who: ObjId| faults.push(format!("{:?} {id:?}: {what} {who:?}", building.typ));
        let belongs = |s: ObjId| {
            matches!(self.obj(s).map(|o| &o.kind), Some(Kind::Figure(f)) if f.player == player
                && matches!(&f.role, Role::Soldier(soldier) if soldier.home == Some(id)))
        };
        let task = |s: ObjId| self.mission(s).map(|m| &m.task);
        for &s in &garrison.on_mission {
            if !belongs(s) || !matches!(task(s), Some(Task::Attack(_) | Task::Help { .. })) {
                fault("strange soldier outside", s);
            }
        }
        for &s in &garrison.attackers {
            if !matches!(task(s), Some(Task::Attack(attack)) if attack.goal == Some(id)) {
                fault("attacked by the wrong one", s);
            }
        }
        for &s in &garrison.helpers {
            if !matches!(task(s), Some(Task::Help { goal, .. }) if *goal == Some(id)) {
                fault("helped by the wrong one", s);
            }
        }
        if let Some(s) = garrison.defender
            && !(belongs(s) && matches!(task(s), Some(Task::Defend { .. })))
        {
            fault("wrong defender", s);
        }
        if let What::Military(military) = &building.what {
            for &s in &military.troops {
                if !belongs(s) || self.world.figures(self.pos(id)).contains(&s) || self.pos(s) != self.pos(id) {
                    fault("wrong soldier inside", s);
                }
            }
            for &s in &military.ordered {
                if !belongs(s) || self.mission(s).is_some() {
                    fault("wrong soldier ordered", s);
                }
            }
            for &s in &military.far_capturers {
                if !matches!(task(s), Some(Task::Attack(attack)) if attack.goal == Some(id)) {
                    fault("wrong soldier follows", s);
                }
            }
            for &ware in military.ordered_coins.iter().chain(&military.ordered_armor) {
                if !self.exists(ware) || self.ware(ware).goal != Some(id) {
                    fault("wrong ware ordered", ware);
                }
            }
            if military.never_occupied && !military.troops.is_empty() {
                fault("not occupied, but inside is", military.troops[0]);
            }
            if military.capturing && military.capturers == 0 {
                fault("captured by nobody", id);
            }
        }
    }

    fn check_soldier(&self, id: ObjId, phase: Phase, soldier: &Soldier, faults: &mut Vec<String>) {
        let mut fault = |what: String| faults.push(format!("soldier {id:?}: {what}"));
        if let Some(home) = soldier.home {
            let garrison = self.obj(home).and_then(|o| match &o.kind {
                Kind::Building(building) => Some((&building.garrison, &building.what)),
                _ => None,
            });
            let known = garrison.is_some_and(|(garrison, what)| {
                garrison.on_mission.contains(&id)
                    || garrison.defender == Some(id)
                    || matches!(what, What::Military(m) if m.troops.contains(&id) || m.ordered.contains(&id))
            });
            if !known {
                fault(format!("his home {home:?} does not know him"));
            }
        }
        let Some(mission) = &soldier.mission else { return };
        if !matches!(mission.act, Act::Lost | Act::TravelsHome) && phase != Phase::Job {
            fault(format!("wanders about, but does {:?}", mission.act));
        }
        if let Some(enemy) = mission.enemy
            && self.mission(enemy).and_then(|m| m.enemy) != Some(id)
        {
            fault(format!("his enemy {enemy:?} does not know him"));
        }
        match &mission.task {
            Task::Attack(attack) => {
                if let Some(goal) = attack.goal {
                    let known = matches!(self.obj(goal).map(|o| &o.kind), Some(Kind::Building(b))
                        if b.garrison.attackers.contains(&id)
                            || matches!(&b.what, What::Military(m) if m.far_capturers.contains(&id)));
                    if !known {
                        fault(format!("his goal {goal:?} does not know him"));
                    }
                }
                if let Some(helper) = attack.hunter
                    && !matches!(self.mission(helper).map(|m| &m.task),
                        Some(Task::Help { attacker, .. }) if *attacker == Some(id))
                {
                    fault(format!("the helper {helper:?} is not after him"));
                }
            }
            Task::Help { attacker, goal } => {
                if let Some(attacker) = attacker
                    && !matches!(self.mission(*attacker).map(|m| &m.task),
                        Some(Task::Attack(attack)) if attack.hunter == Some(id))
                {
                    fault(format!("the attacker {attacker:?} does not know him"));
                }
                if let Some(goal) = goal
                    && !matches!(self.obj(*goal).map(|o| &o.kind), Some(Kind::Building(b))
                        if b.garrison.helpers.contains(&id))
                {
                    fault(format!("the building {goal:?} does not know its helper"));
                }
            }
            Task::Defend { attacker } => {
                if let Some(attacker) = attacker
                    && !matches!(self.mission(*attacker).map(|m| &m.task), Some(Task::Attack(_)))
                {
                    fault(format!("the attacker {attacker:?} is gone"));
                }
            }
        }
        // Whoever stands must be waiting for something.
        let waits = matches!(
            mission.act,
            Act::WaitingForFight
                | Act::AroundBuilding
                | Act::WaitingForDefender
                | Act::DefenderWaiting
                | Act::Fighting
                | Act::FightingDefender
        );
        let on_map = self.world.figures(self.pos(id)).contains(&id);
        if on_map && !waits && !self.fig(id).waiting && self.walk(id).timer.is_none() {
            fault(format!("stands about, but does {:?}", mission.act));
        }
    }

    /// The stock of a player is kept by hand; count again.
    fn check_stock(&self, player: u8, faults: &mut Vec<String>) {
        let own = self.player(player);
        let mut goods = Table::<u32, GOODS>::default();
        let mut people = Table::<u32, JOBS>::default();
        let mut armored = [0u32; RANKS];
        let mut inside = Vec::new();
        for (_, object) in self.objects() {
            match &object.kind {
                Kind::Building(b) if b.node.player == player => match &b.what {
                    What::Warehouse(w) => {
                        inside.extend(b.garrison.leaving.iter().copied());
                        inside.extend(w.harbor.people.iter().chain(&w.harbor.soldiers).map(|&(id, _)| id));
                        if let Some(expedition) = w.harbor.expedition {
                            goods[Good::Boards] += expedition.boards;
                            goods[Good::Stones] += expedition.stones;
                            people[Job::Builder] += u32::from(expedition.builder);
                        }
                        for good in Good::ALL {
                            goods[good] += w.visual.goods[good];
                        }
                        for job in Job::ALL {
                            people[job] += w.visual.people[job];
                            people[job] += job.rank().map_or(0, |rank| w.reserve[rank]);
                        }
                        for (rank, count) in armored.iter_mut().enumerate() {
                            *count += w.visual.armored[rank] + w.reserve_armored[rank];
                        }
                    }
                    What::Usual(u) => {
                        for (&good, &count) in b.typ.info().goods.iter().zip(&u.goods) {
                            goods[good.counted()] += u32::from(count);
                        }
                    }
                    What::Military(m) => {
                        goods[Good::Coins] += m.coins;
                        goods[Good::Armor] += m.armor;
                    }
                },
                Kind::BurnedWarehouse(b) if b.player == player => {
                    for job in Job::ALL {
                        people[job] += b.people[job];
                    }
                    for (count, more) in armored.iter_mut().zip(b.armored) {
                        *count += more;
                    }
                }
                _ => {}
            }
        }
        for &id in &own.ships {
            let (cargo, (job, count)) = self.implied_cargo(id);
            for (good, count) in cargo {
                goods[good] += count;
            }
            people[job] += count;
        }
        for &id in &own.wares {
            if self.exists(id) && !matches!(self.ware(id).state, WareState::InWarehouse | WareState::WaitingForShip) {
                goods[self.ware(id).good.counted()] += 1;
            }
        }
        // Caravans belong to nobody, but they are still seen inside until they go.
        for id in inside.iter().copied().filter(|&id| self.trader(id).is_some()) {
            people[self.fig(id).job] -= 1;
            if let Some(good) = self.trader_load(id) {
                goods[good.counted()] -= 1;
            }
        }
        for (id, object) in self.objects() {
            // Between two frames a command may have left somebody who ends with the next one.
            if let Kind::Figure(f) = &object.kind
                && f.player == player
                && !matches!(f.role, Role::Trader(_))
                && !self.events.kill.contains(&id)
                && (f.belongs_to_warehouse() || !inside.contains(&id))
            {
                if f.job == Job::BoatCarrier {
                    people[Job::Helper] += 1;
                    goods[Good::Boat] += 1;
                } else {
                    people[f.job] += 1;
                    if let Some(rank) = f.job.rank().filter(|_| f.armored) {
                        armored[rank] += 1;
                    }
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
        if armored != own.stock.armored {
            faults.push(format!("player {player}: {armored:?} wear armour, the stock says {:?}", own.stock.armored));
        }
    }
}
