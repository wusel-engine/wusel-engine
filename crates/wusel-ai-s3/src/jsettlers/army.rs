// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Towers, weapons, defence and attack (`MountTowerModule`, `SoldierProductionModule`,
//! `UpgradeSoldiersModule`, `SimpleDefenseStrategy`, `SimpleAttackStrategy`).

use super::{Mind, Scene};
use std::collections::BTreeSet;
use wusel_match::ai::Temper;
use wusel_s3::arena::MovableId;
use wusel_s3::building::Building;
use wusel_s3::command::Command;
use wusel_s3::geo::{Pos, at};
use wusel_s3::ground::Ground;
use wusel_s3::kinds::BuildingKind::*;
use wusel_s3::kinds::{Arm, MovableKind, SoldierClass};
use wusel_s3::movable::units::Mode;
use wusel_s3::movable::{Job, Movable, soldier::Duty};

/// With more soldiers than so many it attacks a tenth more eagerly for each so many more.
const LARGE_ARMY: u32 = 100;
const MORE_EAGER: u32 = 25;
/// No attack with fewer, and none with more than half as many wounded.
const FEWEST_ATTACKERS: u32 = 20;
/// Against so many bowmen others do not even get close.
const DEADLY_BOWMEN: u32 = 300;
/// Whoever is this close to where it shall go is there.
const CLOSE: i32 = 12;

/// The soldiers who take orders, without those another part of the army needs.
pub struct Troops<'a> {
    pub free: Vec<&'a Movable>,
}

impl<'a> Troops<'a> {
    pub fn new(s: &Scene<'a>, busy: &BTreeSet<MovableId>) -> Self {
        let is_free = |m: &&Movable| {
            let has_duty = matches!(&m.job, Job::Unit(u) if u.soldier.duty != Duty::Free);
            m.player == s.v.me() && m.kind.is_soldier() && m.visible && !has_duty && !busy.contains(&m.id)
        };
        Self { free: s.v.state().movables.iter().filter(is_free).collect() }
    }

    /// Takes everybody and sends them who is not on the way there or in a fight already.
    fn send_all(&mut self, to: Pos, commands: &mut Vec<Command>) {
        let goes = |m: &Movable| match &m.job {
            Job::Unit(u) => {
                u.soldier.enemy.is_some() || [u.order, u.goes_to].iter().flatten().any(|p| p.distance(to) <= CLOSE)
            }
            _ => true,
        };
        let sent = |m: &&&Movable| m.pos.distance(to) > CLOSE && !goes(m);
        let movables: Vec<MovableId> = self.free.iter().filter(sent).map(|m| m.id).collect();
        if !movables.is_empty() {
            commands.push(Command::Move { movables, to });
        }
        self.free.clear();
    }
}

fn is_infantry(kind: MovableKind) -> bool {
    kind.soldier_class() == Some(SoldierClass::Infantry)
}

fn count(s: &Scene, arm: Arm) -> u32 {
    (0..3).map(|level| s.census.movables(s.v.people().soldier(arm, level))).sum()
}

impl Mind {
    /// Everything about soldiers, in the order of what is most important.
    pub(super) fn command_army(&mut self, s: &Scene, commands: &mut Vec<Command>) {
        let patients = self.patients.keys().copied().collect();
        let mut troops = Troops::new(s, &patients);
        self.man_towers(s, &mut troops, commands);
        self.order_weapons(s, commands);
        self.promote(s, commands);
        self.defend(s, &mut troops, commands);
        self.attack(s, &mut troops, commands);
        self.regroup(s, &troops, commands);
    }

    fn man_towers(&self, s: &Scene, troops: &mut Troops, commands: &mut Vec<Command>) {
        let (c, r) = (s.census, s.v.reader());
        for b in c.buildings.iter().filter(|b| b.kind.is_military() && b.is_finished()) {
            let has_room = [SoldierClass::Infantry, SoldierClass::Bowman].iter().any(|&class| {
                let g = r.garrison(b.id, class);
                g.inside + g.coming + g.wanted < g.places
            });
            if has_room {
                commands.push(Command::FillTower { building: b.id });
            }
            // the tower calls those who are not too far away by itself
            let door = b.door();
            let can_go = |m: &&&Movable| {
                is_infantry(m.kind) && (!self.fixes.dry_marches || s.v.land().connected(m.pos, door, false))
            };
            if !b.is_occupied()
                && let Some(m) = troops.free.iter().filter(can_go).min_by_key(|m| m.pos.distance(door)).copied()
                && m.pos.distance(door) > s.v.numbers().call_radius
            {
                commands.push(Command::MoveAs { movables: vec![m.id], to: door, mode: Mode::Walk });
                troops.free.retain(|other| other.id != m.id);
            }
        }
    }

    /// Swords to begin with, for only swordsmen can hold towers in the beginning.
    fn order_weapons(&self, s: &Scene, commands: &mut Vec<Command>) {
        let c = s.census;
        let missing = |arm, enough: u32| enough.saturating_sub(count(s, arm));
        let (swords, spears) = (missing(Arm::Swordsman, 10), missing(Arm::Pikeman, 20));
        let bowmen = count(s, Arm::Bowman) * self.strength(s) / 1000;
        // numbers to make first, and then shares, of swords, spears and bows
        let (orders, shares) = if self.fixes.mixed_army {
            ([swords, 0, 0], [1000, 300, 700])
        } else if swords > 0 {
            ([swords, 0, 0], [0, 1000, 0])
        } else if spears > 0 {
            ([0, spears, 0], [0, 300, 1000])
        } else if bowmen < DEADLY_BOWMEN {
            ([0; 3], [0, 300, 1000])
        } else {
            ([0; 3], [0, 0, 1000])
        };
        let Some(partition) = s.v.reader().partition(c.base) else { return };
        let now = &partition.settings.production;
        let at = c.center;
        for ((good, amount), share) in s.v.people().weapons().into_iter().zip(orders).zip(shares) {
            if now.ordered(good) != amount {
                commands.push(Command::OrderGoods { at, good, amount });
            }
            if now.weapon_shares.get(good) != share {
                commands.push(Command::SetProductionShare { at, good, share });
            }
        }
    }

    fn promote(&self, s: &Scene, commands: &mut Vec<Command>) {
        let mana = &s.v.own().mana;
        let first = [Arm::Bowman, Arm::Pikeman, Arm::Swordsman].into_iter().find(|&arm| mana.can_promote(arm, s.v.numbers()));
        commands.extend(first.map(|arm| Command::Promote { arm }));
    }

    /// How strong the own soldiers are abroad, in thousandths.
    fn strength(&self, s: &Scene) -> u32 {
        s.v.reader().combat_strength(s.v.me(), false).max(0) as u32
    }

    /// Everybody against whoever has come.
    fn defend(&self, s: &Scene, troops: &mut Troops, commands: &mut Vec<Command>) {
        if s.v.reader().peace() {
            return;
        }
        let enemy = s.v.reader().invaders(s.v.me()).find(|m| s.v.sees(m.pos));
        if let Some(enemy) = enemy {
            troops.send_all(enemy.pos, commands);
        }
    }

    /// Against the weakest, as soon as there are enough and weapons are made at home.
    fn attack(&mut self, s: &Scene, troops: &mut Troops, commands: &mut Vec<Command>) {
        let has_all = [CoalMine, IronMine, IronMelt, Weaponsmith, Barrack].iter().all(|&k| s.census.finished[k] > 0);
        let wounded = self.patients.len() as u32;
        let ready = troops.free.len() as u32;
        self.attacks = false;
        let peaceful = self.temper == Temper::Peaceful;
        if peaceful || !has_all || ready == 0 || 2 * wounded > ready || s.v.reader().waits_for_war() {
            return;
        }
        let mut enemies: Vec<(u32, u8)> = s.v.enemies().map(|p| (s.v.soldiers_of(p), p)).collect();
        enemies.sort_unstable();
        // whoever nobody can walk to or knows about is no target
        let target = enemies.iter().find_map(|&(soldiers, p)| Some((soldiers, self.target(s, p, troops)?)));
        let Some((soldiers, door)) = target else { return };
        let is_deadly = {
            let bowmen = s.v.enemy_soldiers().filter(|m| m.kind.shoots());
            bowmen.count() as u32 > DEADLY_BOWMEN
        };
        if is_deadly && !self.fixes.mixed_army {
            troops.free.retain(|m| m.kind.shoots());
        }
        let bored = if self.fixes.breaks_peace { ready.saturating_sub(LARGE_ARMY) / MORE_EAGER } else { 0 };
        // in thousandths
        let effective = troops.free.len() as u32 * self.strength(s);
        let eagerness = (self.level().eagerness + bored) * self.temper.of(0, 2, 3) / 2;
        if effective >= FEWEST_ATTACKERS * 1000 && effective * eagerness > soldiers * 10_000 {
            self.attacks = true;
            troops.send_all(door, commands);
        }
    }

    /// The door of the tower of an enemy that is nearest to the middle of the own ones.
    fn target(&self, s: &Scene, enemy: u8, troops: &Troops) -> Option<Pos> {
        let own = s.census.buildings.iter().filter(|b| b.kind.is_military());
        let own: Vec<(i32, i32)> = own.map(|b| b.pos.xy()).collect();
        let count = (own.len() as i32).max(1);
        let middle = at(own.iter().map(|p| p.0).sum::<i32>() / count, own.iter().map(|p| p.1).sum::<i32>() / count);
        let from = troops.free.first()?.pos;
        let is_target = |b: &&Building| {
            b.player == enemy
                && b.kind.is_military()
                && b.is_finished()
                && (!self.fixes.dry_marches || s.v.land().connected(from, b.door(), false))
        };
        let towers = s.v.enemy_buildings().filter(is_target);
        towers.min_by_key(|b| (b.pos.distance(middle), b.id)).map(Building::door)
    }
}
