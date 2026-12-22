// SPDX-License-Identifier: GPL-3.0-or-later

//! The shipwright who builds ships on the shore (part 2c). Boats are made in the house like any
//! other good ([`work`](super::work)).

use crate::State;
use crate::arena::ObjId;

impl State {
    /// He has waited long enough in the house (`Pause`), or has worked long enough at a hull
    /// (`Working`). To begin he reserves the node of the hull (`task.place`), uses up goods
    /// ([`State::consume_goods`]) and walks there (`ToWorkplace`). Until then he finds nothing.
    pub(super) fn shipwright_event(&mut self, id: ObjId, building: ObjId) {
        self.pause_again(id, building);
    }

    /// He has made a step to the hull (`ToWorkplace`) or home (`Return`, see
    /// [`State::walk_back`]).
    pub(super) fn shipwright_walked(&mut self, _id: ObjId, _building: ObjId) {}
}
