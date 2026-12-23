//! For the tests that guard the layouts of a game.
//!
//! ```ignore
//! let traced = check::complete(tracer.registry_unchecked());
//! check::matches(&HISTORY, &traced, concat!(env!("CARGO_MANIFEST_DIR"), "/layouts"));
//! ```

use crate::{History, diff};
use serde_reflection::{ContainerFormat, Format, FormatHolder, Registry};
use std::collections::BTreeSet;

/// Panics if the tracer has not seen every variant of an enum. (It explores
/// one behind a `Vec` or `Option` only once: trace each enum by itself.)
pub fn complete(layout: Registry) -> Registry {
    let mut missing = Vec::new();
    for (name, c) in &layout {
        if let ContainerFormat::Enum(variants) = c
            && !variants.keys().copied().eq(0..variants.len() as u32)
        {
            missing.push(name.as_str());
        }
    }
    assert!(missing.is_empty(), "enums that are not fully traced: {}: trace them by themselves", missing.join(", "));
    layout
}

/// Only what belongs to the type `root`. (Enums that were traced by themselves need not be part of
/// it.)
pub fn part_of(root: &str, layout: Registry) -> Registry {
    let mut open = vec![root.to_string()];
    let mut found = Registry::new();
    while let Some(name) = open.pop() {
        if let Some(c) = layout.get(&name).filter(|_| !found.contains_key(&name)) {
            let mut c = c.clone();
            c.visit_mut(&mut |f: &mut Format| {
                if let Format::TypeName(n) = f {
                    open.push(n.clone());
                }
                Ok(())
            })
            .expect("a complete layout");
            found.insert(name, c);
        }
    }
    found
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
