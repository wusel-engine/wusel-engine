//! The town of a player who has lost stands still ([`crate::agreed::Agreed::town_rests`]).
//!
//! In the original the houses of such a player are switched off, and that is all: tower sites are
//! built on, homes let people out, tools are taken up, specialists finish what they were sent for.
//! With this rule everybody lays down the work: carriers and thieves put down what they have in
//! their hands, sites are left as they are, nobody learns a trade or goes to the barracks any more.
//! Workers finish the round they are on and stay in their house. Soldiers and vehicles go where
//! they were sent and stay there.
//!
//! The same goes for whoever has given up for good ([`Game::fall`]), whatever was agreed; there nobody
//! fights any more either, and all stand where they are.
//!
//! It is looked at with every economy pass, not in the middle of somebody's update (a script can
//! declare a player beaten at any time).

use crate::entity::{Activity, Id, Kind};
use crate::game::{Command, Game};
use crate::military::bt;
use crate::trade::Courier;

impl Game {
    /// Nobody of `player` works any more.
    pub fn town_rests(&self, player: u8) -> bool {
        self.tweaks.agreed.town_rests() && self.defeated(player) || self.stands(player)
    }

    /// The people of `player` do nothing more at all.
    pub fn stands(&self, player: u8) -> bool {
        self.mil.players.get(usize::from(player).wrapping_sub(1)).is_some_and(|p| p.stands)
    }

    /// The computer player of the rules does nothing, or goes on.
    pub fn rest_computer(&mut self, player: u8, on: bool) {
        if let Some(off) = self.script.ai_off.get_mut(usize::from(player)).filter(|_| player > 0) {
            *off = on;
        }
    }

    /// Soldiers and vehicles stop where they are.
    pub(crate) fn halt(&mut self, player: u8) {
        let own: Vec<(Id, bool)> = self.entities.of(player).filter(|e| e.alive && e.owner == player).map(|e| (e.id, matches!(e.kind, Kind::Vehicle(_)))).collect();
        let vehicles = own.iter().filter(|(_, v)| *v).map(|(id, _)| *id).collect();
        self.apply(0, &Command::StopVehicles { player, ids: vehicles });
        let units: Vec<Id> = own.into_iter().filter(|(id, v)| !v && self.unit(*id).is_some()).map(|(id, _)| id).collect();
        for id in units {
            // (forced: he does not look for somebody to fight on the way)
            let to = self.entity_pos(id);
            self.apply(0, &Command::MoveUnits { player, ids: vec![id], to, flags: 4 });
        }
    }

    /// This one belongs to such a player.
    pub(crate) fn rests(&self, id: Id) -> bool {
        self.entities.get(id).is_some_and(|e| self.town_rests(e.owner))
    }

    /// Whoever still works for a beaten player lays it down.
    pub(crate) fn rest_beaten(&mut self) {
        for player in 1..=self.players.len() as u8 {
            if self.town_rests(player) {
                self.rest(player);
            }
        }
    }

    fn rest(&mut self, player: u8) {
        let own: Vec<Id> = self.entities.of(player).filter(|e| e.alive && e.owner == player).map(|e| e.id).collect();
        // (sites first: they let their people go)
        let works = |g: &Game, id: Id| g.entities.building(id).is_some_and(|b| b.working && (b.site.is_some() || !bt::is_tower(b.btype)));
        let open: Vec<Id> = own.iter().copied().filter(|&id| works(self, id)).collect();
        if !open.is_empty() {
            self.many_houses(|g| {
                for id in open {
                    if works(g, id) {
                        g.set_working(id, false);
                    }
                }
            });
        }
        for id in own {
            let Some(e) = self.entities.get(id).filter(|e| e.alive) else { continue };
            let Kind::Settler(s) = &e.kind else { continue };
            match s.activity.clone() {
                Activity::Job(run) if run.return_to.is_some() => self.leave_job(id, &run),
                Activity::Convert { profession, tool_pile, then } => {
                    self.never_arrives(id);
                    self.release_slot_if_empty(tool_pile);
                    self.conversion_failed(id, profession, then);
                }
                Activity::Specialist => self.spec_lays_down(id),
                Activity::Dark => self.dark_lays_down(id),
                Activity::Courier if matches!(self.veh.couriers.get(&id), Some(Courier::Ammo { .. } | Courier::Trade { .. })) => {
                    self.courier_released(id);
                }
                _ if self.unit(id).is_some_and(|u| u.recruit.is_some()) => self.cancel_recruit(id),
                _ => {}
            }
        }
    }
}
