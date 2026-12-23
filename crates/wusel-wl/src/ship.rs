// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What the rest of the rules asks about ships and ferries. There are none
//! yet: ports are warehouses, and nobody builds ships.

use crate::arena::Id;
use crate::ground::Pt;
use crate::state::State;

impl State {
    /// A port gets its place at the water.
    pub(crate) fn build_dock(&mut self, _port: Id) {}

    pub(crate) fn remove_dock(&mut self, _port: Id) {}

    /// Another ship would be of use to this yard's fleet.
    pub(crate) fn ship_wanted(&self, _yard: Id) -> bool {
        false
    }

    /// Free places at the shore where the yard can build one.
    pub(crate) fn ship_places(&self, _yard: Id, _radius: u32) -> Vec<Pt> {
        Vec::new()
    }

    pub(crate) fn ferry_wanted_by(&self, _yard: Id) -> bool {
        false
    }

    /// A ferry put into the water here would find work.
    pub(crate) fn ferry_wanted(&self, _owner: u8, _p: Pt) -> bool {
        false
    }
}
