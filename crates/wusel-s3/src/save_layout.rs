// SPDX-License-Identifier: GPL-3.0-or-later

//! Savegames of older versions of Settlers III matches: every layout the state ever had (`layouts/*.json`),
//! what was renamed, and what a converted state needs besides. See [`wusel_layout`].
//!
//! Savegames of every released version must keep loading in every later one: never drop a layout
//! from [`HISTORY`], never use a format number twice. How to make a new one: the test below says it.

use crate::arena::BuildingId;
use crate::building::Part;
use crate::kinds::Good;
use crate::state::{SAVE_VERSION, State};
pub use wusel_layout::{History, Layout};

macro_rules! layout {
    ($format:expr, $versions:expr, $file:expr) => {
        Layout { format: $format, versions: $versions, json: include_str!(concat!("../layouts/", $file)) }
    };
}

/// The current layout is that of [`SAVE_VERSION`].
pub static HISTORY: History = History {
    root: "State",
    current: SAVE_VERSION as u32,
    layouts: &[
        layout!(8, "0.6.0 –", "8.json"),
        layout!(7, "0.5 with network protocols 23 and 24", "7.json"),
        layout!(6, "0.5 after 0.5.1719", "6.json"),
        layout!(5, "0.5 after 0.5.1477", "5.json"),
        layout!(4, "0.5 with network protocol 17 – 19", "4.json"),
        layout!(3, "0.5", "3.json"),
        layout!(2, "0.4.0 – 0.4.357", "2.json"),
    ],
    renames: &[],
};

/// Fix-ups of a converted state whose new fields need more than their zero value; `from` is the
/// format it was written in. Keep each step, oldest first, so that a save of any age goes
/// through all of them.
pub fn upgrade(state: &mut State, from: u32) {
    debug_assert!(from <= HISTORY.current);
    if from < 3 {
        // the peoples from The Settlers IV brought goods and spells
        state.economy.add_goods();
        for player in &mut state.players {
            player.mana.add_spells();
            player.statistics.produced.resize(Good::COUNT, 0);
        }
        for id in state.buildings.ids::<BuildingId>() {
            if let Some(Part::Stock(stock)) = state.buildings.get_mut(id).map(|b| &mut b.part) {
                stock.add_goods();
            }
        }
    }
    if from < 4 {
        // nobody had set a target stock
        state.economy.add_goods();
    }
}

#[cfg(test)]
mod tests {
    use super::HISTORY;
    use serde_reflection::{Registry, Tracer, TracerConfig};
    use wusel_layout::check;

    /// The tracer sees an enum behind a `Vec` or `Option` only once, so each one is traced by
    /// itself; the test names any that is missing here.
    fn trace() -> Registry {
        let mut t = Tracer::new(TracerConfig::default());
        macro_rules! enums {
            ($($t:ty),* $(,)?) => { $( t.trace_simple_type::<$t>().unwrap(); )* };
        }
        enums!(
            crate::kinds::People,
            crate::kinds::Good,
            crate::kinds::MovableKind,
            crate::kinds::BuildingKind,
            crate::kinds::Landscape,
            crate::kinds::Resource,
            crate::building::machine_hall::Product,
            crate::building::Phase,
            crate::building::Part,
            crate::building::tower::Wish,
            crate::building::tower::Place,
            crate::building::trade::Amount,
            crate::command::Command,
            crate::economy::goods::OfferPriority,
            crate::geo::Dir,
            crate::ground::Crop,
            crate::ground::Standing,
            crate::kinds::Arm,
            crate::kinds::SoldierClass,
            crate::kinds::Passage,
            crate::kinds::Priority,
            crate::kinds::Action,
            crate::land::NatureKind,
            crate::land::Stage,
            crate::land::Change,
            crate::magic::Spell,
            crate::magic::Influence,
            crate::movable::bearer::Errand,
            crate::movable::crafts::Craft,
            crate::movable::machine::Aim,
            crate::movable::Job,
            crate::movable::soldier::Duty,
            crate::movable::units::Mode,
            crate::objects::Object,
            crate::objects::Effect,
            crate::search::Goal,
            crate::timer::Task,
            crate::war::Target,
        );
        t.trace_simple_type::<crate::state::State>().unwrap();
        check::complete(check::part_of(HISTORY.root, t.registry_unchecked()))
    }

    /// When this fails, a type that is saved has changed. Raise the format number, write the new
    /// layout with `WUSEL_WRITE_LAYOUT=1` and put it at the top of the list. Old savegames are then
    /// converted: what is new gets nothing (0, false, empty, None, the first variant), what is gone
    /// is dropped. Renamed fields and variants go into `renames`, everything else into `upgrade`.
    #[test]
    fn stored_layout_is_current() {
        check::matches(&HISTORY, &trace(), concat!(env!("CARGO_MANIFEST_DIR"), "/layouts"), 2);
    }
}
