// SPDX-License-Identifier: GPL-3.0-or-later

//! Savegames of older versions: what a match keeps besides the states of its games (each of
//! those has its own `save_layout`). See [`wusel_layout`].
//!
//! Savegames of every released version must keep loading in every later one: never drop a layout,
//! never use a format number twice. How to make a new one: the test below says it.

use wusel_layout::{History, Layout};

/// The number of the layouts in this file. Raise it when a stored type changes.
pub const SAVE_FORMAT: u32 = 16;

macro_rules! layout {
    ($format:expr, $versions:expr, $file:expr) => {
        Layout { format: $format, versions: $versions, json: include_str!(concat!("../layouts/", $file)) }
    };
}

/// Colours, computer players, changed numbers, curves, whose pictures.
pub static BESIDE: History = History {
    root: "Beside",
    current: SAVE_FORMAT,
    layouts: &[
        layout!(16, "0.5 with network protocol 30", "beside/16.json"),
        layout!(15, "0.5 with network protocol 29", "beside/15.json"),
        layout!(14, "0.5 with network protocol 28", "beside/14.json"),
        layout!(13, "0.5 after 0.5.5034", "beside/13.json"),
        layout!(12, "0.5 after 0.5.4880", "beside/12.json"),
        layout!(11, "0.5 with network protocol 26", "beside/11.json"),
        layout!(10, "0.5 with network protocol 25", "beside/10.json"),
        layout!(9, "0.5 with network protocol 24", "beside/9.json"),
        layout!(8, "0.5 after 0.5.2783", "beside/8.json"),
        layout!(7, "0.5 after 0.5.2137", "beside/7.json"),
        layout!(6, "0.5 after 0.5.1719", "beside/6.json"),
        layout!(5, "0.5 after 0.5.1477", "beside/5.json"),
        layout!(4, "0.5 with network protocol 17", "beside/4.json"),
        layout!(3, "0.5", "beside/3.json"),
        layout!(2, "0.4.350 – 0.4.357", "beside/2.json"),
        layout!(1, "0.4.0 – 0.4.205", "beside/1.json"),
    ],
    renames: &[],
};

/// What connects two games on one map.
pub static MIXED: History = History {
    root: "Rest",
    current: SAVE_FORMAT,
    layouts: &[
        layout!(16, "0.5 with network protocol 30", "mixed/16.json"),
        layout!(15, "0.5 with network protocol 29", "mixed/15.json"),
        layout!(14, "0.5 with network protocol 28", "mixed/14.json"),
        layout!(13, "0.5 after 0.5.5034", "mixed/13.json"),
        layout!(12, "0.5 after 0.5.4880", "mixed/12.json"),
        layout!(11, "0.5 with network protocol 26", "mixed/11.json"),
        layout!(10, "0.5 with network protocol 25", "mixed/10.json"),
        layout!(9, "0.5 with network protocol 24", "mixed/9.json"),
        layout!(8, "0.5 after 0.5.2783", "mixed/8.json"),
        layout!(7, "0.5 after 0.5.2137", "mixed/7.json"),
        layout!(6, "0.5 after 0.5.1719", "mixed/6.json"),
        layout!(5, "0.5 after 0.5.1477", "mixed/5.json"),
        layout!(4, "0.5 with network protocol 17", "mixed/4.json"),
        layout!(3, "0.5", "mixed/3.json"),
        layout!(2, "0.4.350 – 0.4.357", "mixed/2.json"),
        layout!(1, "0.4.0 – 0.4.205", "mixed/1.json"),
    ],
    renames: &[],
};

/// What connects Settlers III with the match.
pub static S3_LINK: History = History {
    root: "S3Link",
    current: SAVE_FORMAT,
    layouts: &[
        layout!(16, "0.5 with network protocol 30", "s3-link/16.json"),
        layout!(15, "0.5 with network protocol 29", "s3-link/15.json"),
        layout!(14, "0.5 with network protocol 28", "s3-link/14.json"),
        layout!(13, "0.5 after 0.5.5034", "s3-link/13.json"),
        layout!(12, "0.5 after 0.5.4880", "s3-link/12.json"),
        layout!(11, "0.5 with network protocol 26", "s3-link/11.json"),
        layout!(10, "0.5 with network protocol 25", "s3-link/10.json"),
        layout!(9, "0.5 with network protocol 24", "s3-link/9.json"),
        layout!(8, "0.5 after 0.5.2783", "s3-link/8.json"),
        layout!(7, "0.5 after 0.5.2137", "s3-link/7.json"),
        layout!(6, "0.5 after 0.5.1719", "s3-link/6.json"),
        layout!(5, "0.5 after 0.5.1477", "s3-link/5.json"),
        layout!(4, "0.5 with network protocol 17", "s3-link/4.json"),
        layout!(3, "0.5", "s3-link/3.json"),
    ],
    renames: &[],
};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_reflection::{Tracer, TracerConfig};
    use wusel_layout::check;

    /// When this fails, a type that is saved has changed. Raise the format number, write the new
    /// layouts with `WUSEL_WRITE_LAYOUT=1` and put them at the top of all lists. Old savegames are
    /// then converted: what is new gets nothing (0, false, empty, None, the first variant), what is
    /// gone is dropped, renamed fields and variants go into `renames`.
    #[test]
    fn stored_layouts_are_current() {
        let new = || Tracer::new(TracerConfig::default());
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/layouts");
        let mut t = new();
        t.trace_simple_type::<crate::GameId>().unwrap();
        t.trace_simple_type::<crate::ai::Cheat>().unwrap();
        t.trace_simple_type::<crate::ai::Temper>().unwrap();
        t.trace_simple_type::<crate::race::Goal>().unwrap();
        crate::script::trace(&mut t);
        t.trace_simple_type::<crate::Beside>().unwrap();
        let beside = check::complete(check::part_of(BESIDE.root, t.registry_unchecked()));
        let mut t = new();
        macro_rules! enums {
            ($($t:ty),* $(,)?) => { $( t.trace_simple_type::<$t>().unwrap(); )* };
        }
        enums!(
            wusel_game::ai::eco::Entry,
            wusel_game::ai::eco::Goal,
            wusel_game::animals::AState,
            wusel_game::dark::ShamanSpell,
            wusel_game::dark::Task,
            wusel_game::entity::Activity,
            wusel_game::entity::Kind,
            wusel_game::entity::PileRole,
            wusel_game::entity::RoleState,
            wusel_game::game::Command,
            wusel_game::game::PriorityMove,
            wusel_game::magic::FutureKind,
            wusel_game::military::Mode,
            wusel_game::military::TowerOp,
            wusel_game::screen::News,
            wusel_game::screen::Question,
            wusel_game::script::ScriptOutput,
            wusel_game::specialists::Phase,
            wusel_game::trade::Courier,
            wusel_game::vehicle::Order,
            wusel_game::walk::State,
            wusel_game::world::Edge,
        );
        t.trace_simple_type::<crate::mixed::Rest>().unwrap();
        let mixed = check::complete(check::part_of(MIXED.root, t.registry_unchecked()));
        let mut t = new();
        t.trace_simple_type::<crate::mixed::S3Link>().unwrap();
        let s3_link = check::complete(check::part_of(S3_LINK.root, t.registry_unchecked()));
        // (all are written before one of them complains)
        let done = [(&BESIDE, beside, "beside", 1), (&MIXED, mixed, "mixed", 1), (&S3_LINK, s3_link, "s3-link", 3)]
            .map(|(h, l, name, first)| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check::matches(h, &l, &format!("{folder}/{name}"), first))));
        done.into_iter().for_each(|d| d.unwrap());
    }
}
