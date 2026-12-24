// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Wounded soldiers go to a hospital (`HealSoldiersModule`).

use super::Mind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wusel_ai::chance::Chance;
use wusel_ai::s3::View;
use wusel_s3::arena::{BuildingId, MovableId};
use wusel_s3::building::Building;
use wusel_s3::command::Command;
use wusel_s3::ground::Ground;
use wusel_s3::kinds::BuildingKind::Hospital;
use wusel_s3::movable::units::Mode;
use wusel_s3::movable::{Job, Movable, soldier::Duty};
use wusel_s3::numbers::Numbers;

/// Whoever has at most so much of its health left goes, in percent.
const WOUNDED: i32 = 60;
/// One who waits there already is as bad as so many steps.
const WAITING: i32 = 10;
/// They are told again when they still are not there after this time.
const AGAIN: u32 = 10_000;

/// Where somebody goes, and when that was ordered.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Patient {
    hospital: BuildingId,
    sent: u32,
}

pub type Patients = BTreeMap<MovableId, Patient>;

fn is_wounded(m: &Movable, numbers: &Numbers) -> bool {
    m.health * 100 <= numbers.person(m.kind).health * WOUNDED
}

impl Mind {
    pub(super) fn heal(&mut self, v: View, commands: &mut Vec<Command>) {
        let state = v.state();
        let chance_of_care = self.level().healing;
        let is_open = |b: &&Building| b.player == v.me() && b.kind == Hospital && b.is_finished() && b.is_occupied();
        let hospitals: Vec<&Building> = state.buildings.iter().filter(is_open).collect();
        self.patients.retain(|&id, patient| {
            let is_ill = state.movables.get(id).is_some_and(|m| m.player == v.me() && is_wounded(m, v.numbers()));
            is_ill && hospitals.iter().any(|b| b.id == patient.hospital)
        });
        if hospitals.is_empty() || chance_of_care == 0 {
            return;
        }
        let mut chance = Chance(self.chance);
        let is_free = |m: &&Movable| {
            let has_duty = matches!(&m.job, Job::Unit(u) if u.soldier.duty != Duty::Free);
            m.player == v.me() && m.kind.is_controllable() && !m.kind.is_ship() && m.visible && !has_duty
        };
        for m in state.movables.iter().filter(is_free).filter(|m| is_wounded(m, v.numbers())) {
            if !self.patients.contains_key(&m.id) {
                if !chance.is(chance_of_care as usize, 10) {
                    continue;
                }
                let waiting = |b: &Building| self.patients.values().filter(|p| p.hospital == b.id).count() as i32;
                let can_go = |b: &&&Building| !self.fixes.dry_marches || v.land().connected(m.pos, b.door(), false);
                let best = hospitals.iter().filter(can_go).min_by_key(|b| b.pos.distance(m.pos) + WAITING * waiting(b));
                let Some(best) = best else { continue };
                self.patients.insert(m.id, Patient { hospital: best.id, sent: 0 });
            }
            let Some(patient) = self.patients.get_mut(&m.id) else { continue };
            let Some(b) = hospitals.iter().find(|b| b.id == patient.hospital) else { continue };
            let is_new = patient.sent == 0;
            if m.pos.distance(b.pos) >= v.numbers().house_of(b.people, b.kind).radius && (is_new || v.now() >= patient.sent + AGAIN) {
                patient.sent = v.now().max(1);
                commands.push(Command::MoveAs { movables: vec![m.id], to: b.door(), mode: Mode::Walk });
            }
        }
        self.chance = chance.0;
    }
}
