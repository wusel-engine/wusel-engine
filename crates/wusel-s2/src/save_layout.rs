// SPDX-License-Identifier: GPL-3.0-or-later

//! Savegames of older versions of Settlers II matches: every layout the state ever had (`layouts/*.json`),
//! what was renamed, and what a converted state needs besides. See [`wusel_layout`].
//!
//! Savegames of every released version must keep loading in every later one: never drop a layout
//! from [`HISTORY`], never use a format number twice. How to make a new one: the test below says it.

pub use wusel_layout::{History, Layout};

/// The number of the layout that [`crate::State::save`] writes. Raise it when a stored type changes.
pub const SAVE_FORMAT: u32 = 7;

macro_rules! layout {
    ($format:expr, $versions:expr, $file:expr) => {
        Layout { format: $format, versions: $versions, json: include_str!(concat!("../layouts/", $file)) }
    };
}

/// The current layout is that of [`SAVE_FORMAT`].
pub static HISTORY: History = History {
    root: "State",
    current: SAVE_FORMAT,
    layouts: &[
        layout!(7, "0.6.0 –", "7.json"),
        layout!(6, "0.5.2534 on", "6.json"),
        layout!(5, "0.6.0, first releases", "5.json"),
        layout!(4, "0.5 from network protocol 17 on", "4.json"),
        layout!(3, "0.5.0 – 0.5.1001", "3.json"),
        layout!(2, "0.4.350 – 0.4.357", "2.json"),
        layout!(1, "0.4.0 – 0.4.205", "1.json"),
    ],
    renames: &[],
};

/// Fix-ups of a converted state whose new fields need more than their zero value; `from` is the
/// format it was written in. Keep each step, oldest first, so that a save of any age goes
/// through all of them.
pub fn upgrade(state: &mut crate::State, from: u32) {
    debug_assert!(from <= HISTORY.current);
    if from < 2 {
        // Garrisons, the castle's knights and the order of leaving a store came to the first game.
        for first in state.players.iter_mut().filter_map(|p| p.first.as_mut()) {
            *first = first.with_usual_orders();
        }
    }
    if from < 3 {
        // Goods in a warehouse have a queue of their own.
        let warehouses: Vec<_> = state.players.iter().flat_map(|p| p.warehouses.iter().copied()).collect();
        for id in warehouses {
            state.schedule_goods(id);
        }
        // What the players know is kept in pieces.
        let fog = std::mem::take(&mut state.world.fog);
        state.world.sight = fog.iter().map(|nodes| crate::visibility::Sight::of(nodes)).collect();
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
            crate::animals::Species,
            crate::animals::AnimalState,
            crate::buildings::military::Border,
            crate::buildings::What,
            crate::buildings::warehouse::Item,
            crate::campaign::Campaign,
            crate::campaign::Character,
            crate::campaign::PageKind,
            crate::campaign::Outcome,
            crate::campaign::Preset,
            crate::commands::Command,
            crate::commands::TempleMode,
            crate::commands::ShipOrder,
            crate::data::Good,
            crate::data::Tool,
            crate::data::Job,
            crate::data::Nation,
            crate::data::Quality,
            crate::data::BuildingType,
            crate::fights::FightPhase,
            crate::figures::builder::BuilderState,
            crate::figures::carrier::CarrierKind,
            crate::figures::carrier::CarrierState,
            crate::figures::flag_worker::FlagTask,
            crate::figures::Phase,
            crate::figures::Role,
            crate::figures::planner::PlannerState,
            crate::figures::soldier::Act,
            crate::figures::soldier::Task,
            crate::figures::worker::WorkState,
            crate::flags::FlagLook,
            crate::geometry::Dir,
            crate::ground::SurfaceKind,
            crate::ground::Use,
            crate::ground::ResourceKind,
            crate::ground::Land,
            crate::nature::TreeState,
            crate::nature::Crop,
            crate::nature::FieldState,
            crate::nature::Trace,
            crate::object::Blocking,
            crate::object::Kind,
            crate::pacts::PactKind,
            crate::pacts::PactState,
            crate::pile::PileState,
            crate::roads::RoadKind,
            crate::seas::ShipDir,
            crate::settings::StartWares,
            crate::settings::Pace,
            crate::settings::FirstPace,
            crate::settings::Exploration,
            crate::settings::Objective,
            crate::settings::Task,
            crate::settings::Comparison,
            crate::settings::GoldDeposits,
            crate::settings::Water,
            crate::settings::MineBehavior,
            crate::settings::MineFallback,
            crate::settings::SeaAttack,
            crate::settings::OnCapture,
            crate::settings::CatapultLimit,
            crate::settings::DemolitionBan,
            crate::settings::DefenderSetting,
            crate::settings::RankStrength,
            crate::settings::MilitaryControl,
            crate::settings::Control,
            crate::ships::ShipState,
            crate::statistics::Stat,
            crate::trade::Part,
            crate::visibility::Fog,
            crate::visibility::Piece,
            crate::visibility::Seen,
            crate::wares::Next,
            crate::wares::WareState,
            crate::world::RoadLook,
        );
        t.trace_simple_type::<crate::State>().unwrap();
        check::complete(check::part_of(HISTORY.root, t.registry_unchecked()))
    }

    /// When this fails, a type that is saved has changed. Raise the format number, write the new
    /// layout with `WUSEL_WRITE_LAYOUT=1` and put it at the top of the list. Old savegames are then
    /// converted: what is new gets nothing (0, false, empty, None, the first variant), what is gone
    /// is dropped. Renamed fields and variants go into `renames`, everything else into `upgrade`.
    #[test]
    fn stored_layout_is_current() {
        check::matches(&HISTORY, &trace(), concat!(env!("CARGO_MANIFEST_DIR"), "/layouts"), 1);
    }
}
