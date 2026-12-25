// SPDX-License-Identifier: GPL-3.0-or-later

//! Savegames of older versions of Widelands matches: every layout the state ever had (`layouts/*.json`),
//! what was renamed, and what a converted state needs besides. See [`wusel_layout`].
//!
//! Savegames of every released version must keep loading in every later one: never drop a layout
//! from [`HISTORY`], never use a format number twice. How to make a new one: the test below says it.

pub use wusel_layout::{History, Layout};

/// The number of the layout that [`crate::state::State::save`] writes. Raise it when a stored type
/// changes.
pub const SAVE_FORMAT: u32 = 4;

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
        layout!(4, "0.6.0 –", "4.json"),
        layout!(3, "0.5.0 – 0.5.1719", "3.json"),
        layout!(2, "0.4.350 – 0.4.357", "2.json"),
        layout!(1, "0.4.0 – 0.4.205", "1.json"),
    ],
    renames: &[],
};

/// Fix-ups of a converted state whose new fields need more than their zero value; `from` is the
/// format it was written in. Keep each step, oldest first, so that a save of any age goes
/// through all of them.
pub fn upgrade(state: &mut crate::state::State, from: u32) {
    debug_assert!(from <= HISTORY.current);
    if from < 3 {
        // What the players know of the land is kept in pieces.
        state.players.iter_mut().for_each(|p| p.into_pieces());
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
            crate::bob::Signal,
            crate::bob::Force,
            crate::bob::Progress,
            crate::bob::Task,
            crate::bob::ScoutGoal,
            crate::bob::Job,
            crate::building::Former,
            crate::building::Use,
            crate::economy::Supply,
            crate::economy::Priority,
            crate::economy::Purpose,
            crate::economy::Policy,
            crate::ground::Kind,
            crate::market::Leg,
            crate::market::Told,
            crate::order::Order,
            crate::player::News,
            crate::player::Sea,
            crate::production::Report,
            crate::road::FlagJob,
            crate::script::Main,
            crate::ship::Goal,
            crate::ship::Phase,
            crate::soldier::Preference,
            crate::soldier::Wanted,
            crate::soldier::Side,
            crate::soldier::Way,
            crate::state::Class,
            crate::state::What,
            crate::state::Event,
            crate::training::Status,
            wusel_formats_wl::model::Item,
            wusel_formats_wl::program::Outcome,
            wusel_formats_wl::program::Skill,
            wusel_lua::Status,
            wusel_lua::Value,
            wusel_lua::saved::Cell,
            wusel_lua::saved::One,
            wusel_lua::saved::Op,
            wusel_lua::saved::Two,
            wusel_lua::saved::Up,
            wusel_s2::geometry::Dir,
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
        check::matches(&HISTORY, &trace(), concat!(env!("CARGO_MANIFEST_DIR"), "/layouts"), 1);
    }
}
