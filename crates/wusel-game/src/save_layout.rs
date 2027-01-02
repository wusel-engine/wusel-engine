//! Savegames of older versions of Settlers IV matches: every layout the
//! state ever had (`layouts/*.json`), what was renamed, and what a converted
//! state needs besides. See [`wusel_layout`].
//!
//! Savegames of every released version must keep loading in every later
//! one: never drop a layout from [`HISTORY`], never reuse a format number.

pub use wusel_layout::{History, Layout, diff};

macro_rules! layout {
    ($format:expr, $versions:expr, $file:expr) => {
        Layout { format: $format, versions: $versions, json: include_str!(concat!("../layouts/", $file)) }
    };
}

/// The current layout is `SAVE_FORMAT`'s (`tests/save_format.rs` checks it
/// against the types).
pub static HISTORY: History = History {
    root: "Game",
    current: crate::SAVE_FORMAT,
    layouts: &[
        layout!(22, "0.6", "22.json"),
        layout!(21, "0.5 with network protocol 30", "21.json"),
        layout!(20, "0.5 with network protocol 29", "20.json"),
        layout!(19, "0.5 with network protocol 28", "19.json"),
        layout!(18, "after 0.5.4983", "18.json"),
        layout!(17, "0.5.4983", "17.json"),
        layout!(16, "0.5 with network protocol 26", "16.json"),
        layout!(15, "0.5 with network protocol 25", "15.json"),
        layout!(14, "0.5 with network protocol 24", "14.json"),
        layout!(13, "0.5 with network protocol 23", "13.json"),
        layout!(12, "0.5 with network protocol 22", "12.json"),
        layout!(11, "0.5.2137", "11.json"),
        layout!(10, "0.5 after 0.5.1477", "10.json"),
        layout!(9, "0.5 with network protocol 19", "9.json"),
        layout!(8, "0.5 with network protocol 17", "8.json"),
        layout!(7, "0.5", "7.json"),
        layout!(6, "0.4.350 – 0.4.357", "6.json"),
        layout!(5, "0.4.0 – 0.4.205", "5.json"),
        layout!(4, "0.3.14 – 0.3.15", "4.json"),
        layout!(3, "0.2.34 – 0.3.13", "3.json"),
        layout!(2, "0.2.17 – 0.2.33", "2.json"),
        layout!(0, "0.2.14 – 0.2.16", "0.2.16.json"),
        layout!(0, "0.2.3 – 0.2.13", "0.2.13.json"),
        layout!(0, "0.2.2", "0.2.2.json"),
    ],
    renames: &[
        // 5: maps need not be square
        ("World", "size", "w"),
        ("Fog", "size", "w"),
        ("ResMap", "n", "w"),
    ],
};

/// Fix-ups of a converted state whose new fields need more than their zero
/// value, or whose meaning changed without a change of layout; `from` is the
/// format it was written in (`SAVE_FORMAT` of that release). Runs before the
/// derived caches are rebuilt. Keep each step, oldest first, so a save of
/// any age goes through all of them.
pub fn upgrade(g: &mut crate::game::Game, from: u32) {
    debug_assert!(from <= crate::SAVE_FORMAT);
    if from < 5 {
        // maps were square
        g.world.h = g.world.w;
        g.ai.res.h = g.ai.res.w;
        if let Some(f) = &mut g.explore {
            f.h = f.w;
        }
        // nobody counted: at least what there is now
        g.begin_tally();
    }
    if from < 6 {
        // the ground around trees and stones (once the rules are there)
        g.old_ground = true;
        // ports did without a worker and never asked for one
        let ports: Vec<_> = (g.entities.iter())
            .filter(|e| e.alive)
            .filter(|e| {
                matches!(&e.kind, crate::entity::Kind::Building(b)
                    if b.site.is_none() && crate::trade::is_port(b.btype))
            })
            .map(|e| e.id)
            .collect();
        for id in ports {
            g.sched.register(id, crate::eco::PILE_TICKS);
        }
    }
    if from < 7 {
        more_goods(g);
    }
    if from < 8 {
        // nobody had set a target stock
        for p in &mut g.players {
            p.targets = vec![0; crate::ids::good::COUNT];
        }
    }
    if from < 10 {
        // as it always was in these matches: the original does neither
        g.tweaks.blow_counts = true;
        g.tweaks.beaten_command = true;
    }
    if from < 11 {
        // lookout towers never asked for somebody to stand on them
        let lookouts: Vec<_> = (g.entities.iter())
            .filter(|e| e.alive)
            .filter(|e| matches!(&e.kind, crate::entity::Kind::Building(b) if b.site.is_none() && b.btype == crate::military::bt::LOOKOUT))
            .map(|e| e.id)
            .collect();
        for id in lookouts {
            g.sched.register(id, crate::eco::PILE_TICKS);
        }
        // ground that was off by a single step kept the marks of a levelling that never was, and
        // nothing could be built there any more
        let levelled: std::collections::BTreeSet<usize> = (g.entities.iter())
            .filter(|e| e.alive)
            .filter_map(|e| match &e.kind {
                crate::entity::Kind::Building(b) => b.site.as_ref(),
                _ => None,
            })
            .flat_map(|s| s.dig.iter().map(|d| g.world.idx(d.0)))
            .collect();
        for i in (0..g.world.cells()).filter(|i| !levelled.contains(i)) {
            g.world.flags[i] &= !crate::world::flag::DIG;
        }
    }
    if from < 15 {
        g.peaceful_ones_are_patient();
    }
    if from < 17 {
        g.all_put_down();
    }
    if from < 7 && !g.ai.res.sq.is_empty() {
        // whose land the squares are was a table with a place for each of twenty players
        let cursor = g.ai.res.cursor;
        g.ai_resmap_full();
        g.ai.res.cursor = cursor;
    }
}

/// Lists with a place for every good, from a time with fewer goods.
fn more_goods(g: &mut crate::game::Game) {
    use crate::ids::good::COUNT;
    for p in &mut g.players {
        for list in [&mut p.tool_orders, &mut p.weapon_orders, &mut p.weapon_pct] {
            list.resize(list.len().max(COUNT), 0);
        }
        p.weapons_made.resize(p.weapons_made.len().max(COUNT), Default::default());
        p.produced.resize(p.produced.len().max(COUNT), Default::default());
        p.tally.stock.resize(p.tally.stock.len().max(COUNT), 0);
    }
    g.requests.resize(g.requests.len().max(COUNT), Vec::new());
    for t in g.veh.trade.values_mut() {
        t.orders.resize(t.orders.len().max(COUNT), 0);
        // (`leave` is empty in a save from before it was counted)
        if !t.leave.is_empty() {
            t.leave.resize(t.leave.len().max(COUNT), 0);
        }
    }
}
