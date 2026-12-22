// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The ruins of a warehouse let its people out, a tenth at a time.

use crate::State;
use crate::arena::ObjId;
use crate::data::{JOBS, Job, RANKS};
use crate::figures::Role;
use crate::geometry::Dir;
use crate::object::Kind;
use crate::table::Table;
use serde::{Deserialize, Serialize};

const PHASES: u32 = 10;
const PHASE_LENGTH: u32 = 2;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BurnedWarehouse {
    pub(crate) player: u8,
    phase: u32,
    pub(crate) people: Table<u32, JOBS>,
    pub(crate) armored: [u32; RANKS],
}

impl State {
    pub(crate) fn warehouse_burns(&mut self, warehouse: ObjId) {
        let (p, player) = (self.pos(warehouse), self.node(warehouse).player);
        let stock = &self.warehouse(warehouse).real;
        let burned = BurnedWarehouse { player, phase: 0, people: stock.people.clone(), armored: stock.armored };
        let id = self.add(p, Kind::BurnedWarehouse(Box::new(burned)));
        self.events.add(id, PHASE_LENGTH, 0);
        self.world.add_figure(p, id);
    }

    pub(crate) fn burned_warehouse_event(&mut self, id: ObjId) {
        let p = self.pos(id);
        let free = |d: &Dir| self.person_node(self.world.next(p, *d));
        let dirs: Vec<Dir> = Dir::ALL.into_iter().filter(free).collect();
        let Kind::BurnedWarehouse(burned) = &mut self.get_mut(id).kind else { return };
        let player = burned.player;
        if dirs.is_empty() {
            // Nobody gets out.
            let burned = burned.clone();
            self.remove_figure(id);
            let own = self.player_mut(player);
            for job in Job::ALL {
                own.change_people(job, -(burned.people[job] as i32));
            }
            for (all, lost) in own.stock.armored.iter_mut().zip(burned.armored) {
                *all -= lost;
            }
            return;
        }
        burned.phase += 1;
        let phases_left = PHASES - (burned.phase - 1);
        let last = phases_left == 1;
        for job in Job::ALL {
            let Kind::BurnedWarehouse(burned) = &mut self.get_mut(id).kind else { return };
            let mut count = if last { burned.people[job] } else { burned.people[job] / phases_left };
            if count == 0 {
                continue;
            }
            burned.people[job] -= count;
            // Those who cannot be divided evenly leave in the last direction, so begin with
            // another one each time.
            let first = if dirs.len() <= 1 { 0 } else { self.rng.rand(dirs.len() as u32) as usize };
            let share = count / dirs.len() as u32;
            for i in 0..dirs.len() {
                let dir = dirs[(first + i) % dirs.len()];
                let people = if i + 1 < dirs.len() { share } else { count };
                count -= people;
                for _ in 0..people {
                    self.leaves_ruins(id, job, player, dir);
                }
            }
        }
        if last {
            self.remove_figure(id);
        } else {
            self.events.add(id, PHASE_LENGTH, 0);
        }
    }

    fn leaves_ruins(&mut self, ruins: ObjId, job: Job, player: u8, dir: Dir) {
        let p = self.pos(ruins);
        let figure = self.new_figure(job, p, player, None, Role::Passive);
        self.world.add_figure(p, figure);
        if let Some(rank) = job.rank()
            && let Kind::BurnedWarehouse(burned) = &mut self.get_mut(ruins).kind
            && burned.armored[rank] > 0
        {
            burned.armored[rank] -= 1;
            self.fig_mut(figure).armored = true;
        }
        self.start_wandering(figure, Some(ruins.number));
        self.start_walking(figure, dir);
    }
}
