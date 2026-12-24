// SPDX-License-Identifier: GPL-3.0-or-later

//! War machines: the computer player of the rules never builds one. They wait at the border,
//! drive with the soldiers when those attack, and shoot at big towers and castles, which cost
//! soldiers most. Whoever comes into the own land meets them too.

use super::{Body, scale};
use crate::mind::Aims;
use crate::words::Trait;
use wusel_game::ai::PlayerAi;
use wusel_game::entity::Id;
use wusel_game::game::{Command, Game};
use wusel_game::grid::Pos;
use wusel_game::ids::{building, good};
use wusel_game::military::bt;
use wusel_game::vehicle::{Order, shoots_with_mana, vt};

/// From here they hit, with some room for whoever is in the way.
const NEAR: i32 = 16;
/// Nearer to where they shall be than this is near enough.
const THERE: i32 = 6;
/// The same order again after so many seconds.
const AGAIN: u32 = 60;
/// So many fighters go with each of them.
const FIGHTERS_EACH: u32 = 12;
/// Tribes whose machines shoot with mana want so much of it before they build one.
const MANA: u32 = 90;

/// What a machine was last told, and when.
pub(super) struct Told {
    id: Id,
    uid: u32,
    order: (bool, Pos),
    second: u32,
}

/// So far from `to` on the way from `from`.
fn before(from: Pos, to: Pos, far: i32) -> Pos {
    let way = from.dist(to);
    if way <= far {
        return from;
    }
    Pos::new(to.x + (from.x - to.x) * far / way, to.y + (from.y - to.y) * far / way)
}

impl Body {
    pub(super) fn machines(&mut self, g: &Game, aims: &Aims) {
        let Some(own) = self.own(g) else { return };
        let me = self.player;
        let all = g.vehicles_of(me).into_iter().filter(|&id| g.entities.vehicle(id).is_some_and(|v| v.vtype == vt::WARMACHINE));
        let all: Vec<Id> = all.collect();
        let mut orders = Vec::new();
        self.order_machines(g, own, aims, all.len() as u32, &mut orders);
        self.told_machines.retain(|t| all.contains(&t.id) && g.vehicle_alive(t.id, t.uid));
        let goal = self.machines_go(g, own);
        for id in all {
            let (Some(v), Some(e)) = (g.entities.vehicle(id).filter(|v| v.ready() && v.aboard == 0), g.entities.get(id)) else { continue };
            let with_mana = shoots_with_mana(e.tribe);
            let shots = g.shots_left(id);
            if !with_mana && shots < u32::from(g.max_ammo(id)) / 2 && v.ammo_coming == 0 && g.world.owner_at(e.pos) == me && self.now % 20 < 8 {
                orders.push(Command::RequestAmmo { id });
            }
            let home = || (false, self.front(g, own));
            // (without a shot it is only in the way)
            let (shoots, to) = goal.filter(|_| shots > 0).unwrap_or_else(home);
            let to = if shoots { to } else { before(e.pos, to, if goal.is_some() && shots > 0 { NEAR } else { 0 }) };
            let busy = match v.order {
                Order::Attack { .. } => shoots,
                Order::Move(_) => !shoots,
                _ => false,
            };
            if !shoots && e.pos.dist(to) <= THERE {
                continue;
            }
            let old = self.told_machines.iter().position(|t| t.id == id);
            if let Some(t) = old.map(|i| &self.told_machines[i])
                && t.order.0 == shoots
                && t.order.1.dist(to) <= THERE
                && (busy || t.second + AGAIN > self.now)
            {
                continue;
            }
            let told = Told { id, uid: e.uid, order: (shoots, to), second: self.now };
            match old {
                Some(i) => self.told_machines[i] = told,
                None => self.told_machines.push(told),
            }
            orders.push(match shoots {
                true => Command::VehicleAttack { player: me, ids: vec![id], at: to },
                false => Command::MoveVehicles { player: me, ids: vec![id], to },
            });
        }
        orders.into_iter().for_each(|c| self.order(c));
    }

    /// One after the other, and only with soldiers who go along.
    fn order_machines(&self, g: &Game, own: &PlayerAi, aims: &Aims, has: u32, orders: &mut Vec<Command>) {
        let halls = own.census.buildings.iter().filter(|x| x.built && x.btype == building::VEHICLEHALL);
        let halls: Vec<Id> = halls.map(|x| x.id).collect();
        let open = |id: Id| g.workshop(id).is_some_and(|w| w.orders[usize::from(vt::WARMACHINE)] > 0 || w.current != 0);
        if halls.is_empty() || halls.iter().any(|&id| open(id)) || aims.peace {
            return;
        }
        let tribe = g.tribe_of(self.player);
        if shoots_with_mana(tribe) && g.players[usize::from(self.player) - 1].mana < MANA * (has + 1) {
            return;
        }
        let fighters = self.own_army(g).map_or(0, |a| a.0);
        let most = scale(aims.of(Trait::Attack).max(aims.of(Trait::Defence)), 0, 2, 5) as u32;
        let iron = own.census.stock(good::IRONBAR);
        if has < most.min(fighters / FIGHTERS_EACH) && iron > 0 {
            orders.push(Command::WorkshopOrder { id: halls[0], vtype: vt::WARMACHINE, delta: 1 });
        }
    }

    /// Where they are needed, and whether they shoot at a building there.
    fn machines_go(&self, g: &Game, own: &PlayerAi) -> Option<(bool, Pos)> {
        if let Some(at) = self.attacked_at {
            return Some((false, at));
        }
        let attack = &own.mil.as_ref()?.attack;
        let e = g.entities.get(attack.target).filter(|e| attack.state > 0 && e.alive && e.uid == attack.target_uid && g.enemies(self.player, e.owner))?;
        let strong = g.entities.building(e.id).is_some_and(|x| matches!(x.btype, bt::BIG_TOWER | bt::CASTLE));
        Some((strong, e.pos))
    }

    /// The own tower nearest to a tower of an enemy it knows, or home.
    fn front(&self, g: &Game, own: &PlayerAi) -> Pos {
        let foes = || own.mil.iter().flat_map(|m| m.off.values()).filter(|o| g.enemies(self.player, o.owner)).map(|o| o.pos);
        let towers = own.census.occupied.iter().filter_map(|t| g.entities.get(t.0).filter(|e| e.uid == t.1)).map(|e| (e.pos, e.id));
        let way = |(p, id): (Pos, Id)| Some((foes().map(|f| f.dist(p)).min()?, id, p));
        towers.filter_map(way).min_by_key(|w| (w.0, w.1)).map_or(own.base, |w| w.2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_stop_before_the_enemy() {
        let (a, b) = (Pos::new(10, 10), Pos::new(110, 10));
        assert_eq!(before(a, b, 0), b);
        assert_eq!(before(a, b, 200), a);
        assert_eq!(before(a, b, NEAR).dist(b), NEAR);
    }
}
