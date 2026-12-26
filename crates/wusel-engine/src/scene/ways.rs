// SPDX-License-Identifier: GPL-3.0-or-later

//! What one soldier has been ordered to do is copied to others (the option `copy_orders`): all
//! places he still goes to, and how. The keys are those for the settings of houses.

use super::Scene;
use wusel_game::entity::Id;
use wusel_game::game::Command;
use wusel_game::grid::Pos;
use wusel_game::military::{Mode, Unit};
use wusel_game::orders::mv;

/// The places, one after the other, and what the orders to go there have in common.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    places: Vec<Pos>,
    flags: u8,
}

impl Way {
    /// `None`: he has nothing to do.
    fn of(u: &Unit) -> Option<Way> {
        let how = match u.mode {
            Mode::Forced => mv::FORCED,
            Mode::Guard => mv::GUARD,
            _ => 0,
        };
        let first = u.dest.filter(|_| u.building == 0)?;
        if u.patrol.is_some() {
            // (whoever gets it goes there and back from his own place)
            return Some(Way { places: vec![first], flags: how | mv::PATROL });
        }
        Some(Way { places: std::iter::once(first).chain(u.queue.iter().copied()).collect(), flags: how })
    }

    fn orders(&self, player: u8, ids: &[Id]) -> Vec<Command> {
        let later = |i: usize| if i > 0 { mv::APPEND } else { 0 };
        let order = |(i, to): (usize, &Pos)| Command::MoveUnits { player, ids: ids.to_vec(), to: *to, flags: self.flags | later(i) };
        self.places.iter().enumerate().map(order).collect()
    }
}

impl Scene {
    /// Soldiers are chosen, and their orders can be copied.
    pub(super) fn may_copy_ways(&self) -> bool {
        crate::options::on("copy_orders") && self.ui.units.iter().any(|id| self.session.game().unit(*id).is_some())
    }

    /// The first of the chosen ones who has something to do.
    pub(super) fn copy_way(&mut self) -> bool {
        let g = self.session.game();
        let way = self.ui.units.iter().find_map(|id| Way::of(g.unit(*id)?));
        let any = way.is_some();
        if any {
            self.hand.way = way;
        }
        any
    }

    /// All chosen ones go the same way.
    pub(super) fn paste_way(&mut self) -> bool {
        let g = self.session.game();
        let ids: Vec<Id> = self.ui.units.iter().copied().filter(|id| g.unit(*id).is_some()).collect();
        let orders = self.hand.way.as_ref().map_or_else(Vec::new, |w| w.orders(self.player, &ids));
        let any = !orders.is_empty();
        for c in orders {
            self.player_command(c);
        }
        any
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Pos = Pos { x: 10, y: 20 };
    const THERE: Pos = Pos { x: 40, y: 25 };

    fn orders(u: &Unit) -> Vec<(Pos, u8)> {
        let all = Way::of(u).map_or_else(Vec::new, |w| w.orders(1, &[7, 8]));
        let order = |c| match c {
            Command::MoveUnits { player: 1, ids, to, flags } if ids == [7, 8] => (to, flags),
            other => panic!("{other:?}"),
        };
        all.into_iter().map(order).collect()
    }

    #[test]
    fn all_places_one_after_the_other() {
        let mut u = Unit::new(1);
        assert_eq!(Way::of(&u), None, "he stands");
        u.dest = Some(HERE);
        u.queue.push_back(THERE);
        u.mode = Mode::AttackMove;
        assert_eq!(orders(&u), [(HERE, 0), (THERE, mv::APPEND)]);
        u.mode = Mode::Forced;
        assert_eq!(orders(&u), [(HERE, mv::FORCED), (THERE, mv::FORCED | mv::APPEND)]);
        u.queue.clear();
        (u.mode, u.patrol) = (Mode::AttackMove, Some(THERE));
        assert_eq!(orders(&u), [(HERE, mv::PATROL)]);
        u.building = 3;
        assert_eq!(Way::of(&u), None, "on the way into a tower");
    }
}
