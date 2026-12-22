//! For the tests that guard the layouts of a game.
//!
//! ```ignore
//! let traced = check::complete(tracer.registry_unchecked());
//! check::matches(&HISTORY, &traced, concat!(env!("CARGO_MANIFEST_DIR"), "/layouts"));
//! ```

use crate::{History, diff};
use serde_reflection::{ContainerFormat, Registry};
use std::collections::BTreeSet;

/// Panics if the tracer has not seen every variant of an enum. (It explores
/// one behind a `Vec` or `Option` only once: trace each enum by itself.)
pub fn complete(layout: Registry) -> Registry {
    for (name, c) in &layout {
        if let ContainerFormat::Enum(variants) = c {
            let all = variants.keys().copied().eq(0..variants.len() as u32);
            assert!(all, "the enum {name} is not fully traced: trace it by itself");
        }
    }
    layout
}

/// The traced layout is the stored one of the current format, and every
/// format from `first` on has one. With `WUSEL_WRITE_LAYOUT=1` the traced one
/// is written to `folder` first.
pub fn matches(history: &History, traced: &Registry, folder: &str, first: u32) {
    if std::env::var_os("WUSEL_WRITE_LAYOUT").is_some() {
        let path = format!("{folder}/{}.json", history.current);
        std::fs::write(&path, serde_json::to_string(traced).unwrap()).unwrap();
        eprintln!("wrote {path}");
    }
    let changed = diff(&history.current().registry(), traced);
    assert!(
        changed.is_empty(),
        "the savegame layout of {} changed ({}): raise its format number, write the new layout with \
         WUSEL_WRITE_LAYOUT=1 and add it at the top of the list",
        history.root,
        changed.join(", "),
    );
    let mut seen = BTreeSet::new();
    for l in history.layouts.iter().filter(|l| l.format != 0) {
        assert!(seen.insert(l.format), "save format {} is stored twice", l.format);
    }
    for format in first..=history.current {
        assert!(seen.contains(&format), "save format {format} has no stored layout: old savegames would no longer load");
    }
}
